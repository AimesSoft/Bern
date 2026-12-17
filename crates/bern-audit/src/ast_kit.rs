//! L1: `syn`-based AST honesty, props-field consumption, control registration,
//! and hygiene auditor for GPUI kit crates.

use crate::manifest::KitManifest;
use crate::report::{
    AuditCategory, AuditFinding, AuditReport, AuditSeverity, KitDomainState, KitDomainStatus,
};
use crate::spec_matrix::{
    GPUI_KIT_DOMAINS, INTERACTIVE_CONTROL_METHODS, PropsSchemaRegistry, collect_rs_files,
    find_gpui_kit_domain,
};
use proc_macro2::{Span, TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use syn::spanned::Spanned;
use syn::visit::Visit;

/// Parsed function record indexed across the crate so helper delegation can be traced.
#[derive(Clone)]
struct LocalFnInfo {
    name: String,
    params: Vec<(String, Option<String>)>,
    block: syn::Block,
    rel_file: String,
}

/// Result of scanning a GPUI kit crate's AST.
#[derive(Clone, Debug)]
pub struct KitAstAudit {
    pub files_scanned: usize,
    pub domains: Vec<KitDomainStatus>,
    pub findings: Vec<AuditFinding>,
}

/// Run the full L1 `syn` AST audit against a GPUI kit crate directory.
pub fn audit_kit_sources(
    kit_dir: &Path,
    props_registry: &PropsSchemaRegistry,
    manifest: Option<&KitManifest>,
) -> KitAstAudit {
    let mut rs_files = Vec::new();
    let src_dir = kit_dir.join("src");
    if src_dir.is_dir() {
        collect_rs_files(&src_dir, &mut rs_files);
    } else {
        collect_rs_files(kit_dir, &mut rs_files);
    }

    let mut parsed_files: Vec<(String, String, syn::File)> = Vec::new();
    let mut findings = Vec::new();

    for path in &rs_files {
        let rel = relative_display(kit_dir, path);
        let Ok(source) = std::fs::read_to_string(path) else {
            continue;
        };

        // Always run text-level hygiene checks (local absolute path leaks).
        scan_local_path_leaks(&rel, &source, &mut findings);

        match syn::parse_file(&source) {
            Ok(ast) => parsed_files.push((rel, source, ast)),
            Err(err) => {
                let line = err.span().start().line;
                findings.push(
                    AuditFinding::new(
                        "KIT009",
                        AuditSeverity::Defect,
                        AuditCategory::Defect,
                        rel.clone(),
                        format!("failed to parse Rust source with syn: {err}"),
                    )
                    .with_location(rel, line),
                );
            }
        }
    }

    // Build crate-wide indexes of non-test helper functions and type impl methods
    // so field usage and `Control` registration inside local helpers and
    // `#[derive(IntoElement)]` / `RenderOnce` structs are accurately traced.
    let mut local_fns: BTreeMap<String, Vec<LocalFnInfo>> = BTreeMap::new();
    let mut local_type_impls: BTreeMap<String, Vec<LocalFnInfo>> = BTreeMap::new();
    for (rel, _, ast) in &parsed_files {
        index_local_fns(rel, &ast.items, &mut local_fns, &mut local_type_impls);
    }

    let has_domain_impls = parsed_files
        .iter()
        .any(|(_, _, ast)| items_contain_domain_impl(&ast.items));

    // Track implemented domains and macro-delegated domains.
    let mut implemented: BTreeMap<String, (Vec<String>, String, usize)> = BTreeMap::new();
    let mut delegated: BTreeMap<String, (String, usize)> = BTreeMap::new();
    let mut delegate_all_at: Option<(String, usize)> = None;

    for (rel, _, ast) in &parsed_files {
        let is_theme_file = Path::new(rel)
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == "theme.rs" || n.ends_with("_theme.rs"));

        let mut ctx = FileAuditCtx {
            rel_file: rel,
            is_theme_scope: is_theme_file,
            has_domain_impls,
            props_registry,
            local_fns: &local_fns,
            local_type_impls: &local_type_impls,
            implemented: &mut implemented,
            delegated: &mut delegated,
            delegate_all_at: &mut delegate_all_at,
            findings: &mut findings,
        };
        ctx.audit_items(&ast.items);
    }

    // Apply wildcard `delegate_gpui_kit!(MyKit, all)` to any non-implemented domain.
    if let Some((file, line)) = delegate_all_at {
        for spec in GPUI_KIT_DOMAINS {
            if !implemented.contains_key(spec.id) {
                delegated
                    .entry(spec.id.to_string())
                    .or_insert_with(|| (file.clone(), line));
            }
        }
    }

    // Build the 15-domain status matrix.
    let mut domains = Vec::with_capacity(GPUI_KIT_DOMAINS.len());
    for spec in GPUI_KIT_DOMAINS {
        if let Some((methods, file, line)) = implemented.get(spec.id) {
            domains.push(KitDomainStatus {
                domain: spec.id.to_string(),
                trait_name: spec.trait_name.to_string(),
                state: KitDomainState::Implemented,
                implemented_methods: methods.clone(),
                file: Some(file.clone()),
                line: Some(*line),
            });
        } else if let Some((file, line)) = delegated.get(spec.id) {
            domains.push(KitDomainStatus {
                domain: spec.id.to_string(),
                trait_name: spec.trait_name.to_string(),
                state: KitDomainState::Delegated,
                implemented_methods: Vec::new(),
                file: Some(file.clone()),
                line: Some(*line),
            });
        } else {
            domains.push(KitDomainStatus {
                domain: spec.id.to_string(),
                trait_name: spec.trait_name.to_string(),
                state: KitDomainState::Missing,
                implemented_methods: Vec::new(),
                file: None,
                line: None,
            });
            findings.push(
                AuditFinding::new(
                    "KIT012",
                    AuditSeverity::Info,
                    AuditCategory::Missing,
                    format!("domain:{}", spec.id),
                    format!(
                        "GPUI kit domain `{}` (`{}`) is neither implemented nor explicitly delegated via `delegate_gpui_kit!`",
                        spec.id, spec.trait_name
                    ),
                )
                .with_remediation(format!(
                    "Implement `{}` for your kit type or explicitly delegate it with `delegate_gpui_kit!` and declare `{}` in `bern-kit.toml`.",
                    spec.trait_name, spec.id
                )),
            );
        }
    }

    // Cross-check `bern-kit.toml` `delegated_domains` against AST `delegate_gpui_kit!`.
    if let Some(manifest) = manifest {
        let manifest_delegated: BTreeSet<String> = manifest
            .delegated_domains
            .iter()
            .filter_map(|d| find_gpui_kit_domain(d).map(|spec| spec.id.to_string()))
            .collect();
        let actual_delegated: BTreeSet<String> = domains
            .iter()
            .filter(|d| d.state == KitDomainState::Delegated)
            .map(|d| d.domain.clone())
            .collect();

        for declared in &manifest_delegated {
            if !actual_delegated.contains(declared) {
                findings.push(
                    AuditFinding::new(
                        "KIT010",
                        AuditSeverity::Defect,
                        AuditCategory::Defect,
                        format!("manifest:delegated_domains:{declared}"),
                        format!(
                            "`bern-kit.toml` declares domain `{declared}` as delegated, but source code does not delegate it via `delegate_gpui_kit!`"
                        ),
                    )
                    .with_file("bern-kit.toml")
                    .with_remediation(
                        "Either delegate the domain via `delegate_gpui_kit!` or remove it from `delegated_domains` in `bern-kit.toml`.",
                    ),
                );
            }
        }

        for actual in &actual_delegated {
            if !manifest_delegated.contains(actual) {
                let loc = delegated.get(actual);
                let mut finding = AuditFinding::new(
                    "KIT011",
                    AuditSeverity::Defect,
                    AuditCategory::Defect,
                    format!("domain:{actual}"),
                    format!(
                        "source delegates domain `{actual}` via `delegate_gpui_kit!`, but `bern-kit.toml` does not declare `{actual}` in `delegated_domains`"
                    ),
                )
                .with_remediation(format!(
                    "Add `\"{actual}\"` to `delegated_domains` in `bern-kit.toml` so delegation is transparent."
                ));
                if let Some((file, line)) = loc {
                    finding = finding.with_location(file.clone(), *line);
                }
                findings.push(finding);
            }
        }
    }

    KitAstAudit {
        files_scanned: rs_files.len(),
        domains,
        findings,
    }
}

/// Convenience helper populating an [`AuditReport`] from a [`KitAstAudit`].
pub fn apply_ast_audit_to_report(report: &mut AuditReport, ast: KitAstAudit) {
    report.kit_domains = ast.domains;
    report.metrics.insert(
        "files_scanned".into(),
        serde_json::Value::from(ast.files_scanned),
    );
    report.extend(ast.findings);
}

struct FileAuditCtx<'a> {
    rel_file: &'a str,
    is_theme_scope: bool,
    has_domain_impls: bool,
    props_registry: &'a PropsSchemaRegistry,
    local_fns: &'a BTreeMap<String, Vec<LocalFnInfo>>,
    local_type_impls: &'a BTreeMap<String, Vec<LocalFnInfo>>,
    implemented: &'a mut BTreeMap<String, (Vec<String>, String, usize)>,
    delegated: &'a mut BTreeMap<String, (String, usize)>,
    delegate_all_at: &'a mut Option<(String, usize)>,
    findings: &'a mut Vec<AuditFinding>,
}

impl<'a> FileAuditCtx<'a> {
    fn audit_items(&mut self, items: &[syn::Item]) {
        for item in items {
            match item {
                syn::Item::Mod(item_mod) => {
                    if has_cfg_test(&item_mod.attrs) {
                        continue;
                    }
                    if let Some((_, nested)) = &item_mod.content {
                        let prev = self.is_theme_scope;
                        if item_mod.ident == "theme" {
                            self.is_theme_scope = true;
                        }
                        self.audit_items(nested);
                        self.is_theme_scope = prev;
                    }
                }
                syn::Item::Macro(item_macro) => {
                    if has_cfg_test(&item_macro.attrs) {
                        continue;
                    }
                    self.inspect_macro(item_macro);
                }
                syn::Item::Impl(item_impl) => {
                    if has_cfg_test(&item_impl.attrs) {
                        continue;
                    }
                    self.inspect_impl(item_impl);
                }
                syn::Item::Fn(item_fn) => {
                    if has_cfg_test(&item_fn.attrs) {
                        continue;
                    }
                    let is_pub = matches!(item_fn.vis, syn::Visibility::Public(_));
                    // When a crate implements GpuiKit domain traits, props consumption
                    // and Control registration are audited once at each trait entrypoint
                    // (which transitively traces into local helpers), avoiding duplicate
                    // reports on internal sub-branch helpers.
                    let audit_surface = !self.has_domain_impls && is_pub;
                    self.inspect_function(
                        &item_fn.sig,
                        &item_fn.block,
                        None,
                        audit_surface,
                        item_fn.sig.ident.span(),
                    );
                }
                _ => {}
            }
        }
    }

    fn inspect_macro(&mut self, item_macro: &syn::ItemMacro) {
        let Some(last) = item_macro.mac.path.segments.last() else {
            return;
        };
        if last.ident != "delegate_gpui_kit" {
            return;
        }
        let line = item_macro.mac.path.span().start().line;
        let idents = collect_macro_idents(item_macro.mac.tokens.clone());
        let mut matched_any = false;
        let mut saw_all = false;
        for (ident, span) in idents {
            if ident.eq_ignore_ascii_case("all") {
                saw_all = true;
                continue;
            }
            if let Some(domain) = find_gpui_kit_domain(&ident) {
                matched_any = true;
                let dom_line = span.start().line;
                self.delegated
                    .entry(domain.id.to_string())
                    .or_insert_with(|| (self.rel_file.to_string(), dom_line));
            }
        }
        if saw_all && !matched_any {
            *self.delegate_all_at = Some((self.rel_file.to_string(), line));
        }
    }

    fn inspect_impl(&mut self, item_impl: &syn::ItemImpl) {
        let trait_name = item_impl
            .trait_
            .as_ref()
            .and_then(|(_, path, _)| path.segments.last())
            .map(|seg| seg.ident.to_string());

        let domain_spec = trait_name.as_deref().and_then(find_gpui_kit_domain);

        let mut method_names = Vec::new();
        for impl_item in &item_impl.items {
            if let syn::ImplItem::Fn(method) = impl_item {
                if has_cfg_test(&method.attrs) {
                    continue;
                }
                method_names.push(method.sig.ident.to_string());
                self.inspect_function(
                    &method.sig,
                    &method.block,
                    domain_spec.map(|d| d.id),
                    trait_name.is_some() || matches!(method.vis, syn::Visibility::Public(_)),
                    method.sig.ident.span(),
                );
            }
        }

        if let Some(domain) = domain_spec {
            let line = item_impl.impl_token.span().start().line;
            let entry = self
                .implemented
                .entry(domain.id.to_string())
                .or_insert_with(|| (Vec::new(), self.rel_file.to_string(), line));
            entry.0.extend(method_names);
        }
    }

    fn inspect_function(
        &mut self,
        sig: &syn::Signature,
        block: &syn::Block,
        domain_id: Option<&str>,
        is_surface_entry: bool,
        fn_span: Span,
    ) {
        let fn_name = sig.ident.to_string();
        let fn_line = fn_span.start().line;
        let subject = match domain_id {
            Some(dom) => format!("{dom}::{fn_name}"),
            None => fn_name.clone(),
        };

        // 1. Stub / placeholder checks (`todo!`, `unimplemented!`, panic stub).
        let mut stub_visitor = StubVisitor::default();
        stub_visitor.visit_block(block);
        for (kind, line) in &stub_visitor.stubs {
            self.findings.push(
                AuditFinding::new(
                    "KIT020",
                    AuditSeverity::Defect,
                    AuditCategory::Defect,
                    subject.clone(),
                    format!("stubbed implementation using `{kind}`"),
                )
                .with_location(self.rel_file, *line)
                .with_remediation(
                    "Provide a real GPUI implementation or explicitly delegate the entire domain via `delegate_gpui_kit!`.",
                ),
            );
        }

        // 2. Hardcoded hex color checks (outside theme files/modules).
        if !self.is_theme_scope {
            let mut color_visitor = HardcodedColorVisitor::default();
            color_visitor.visit_block(block);
            for (expr_text, line) in color_visitor.hits {
                self.findings.push(
                    AuditFinding::new(
                        "KIT050",
                        AuditSeverity::Warn,
                        AuditCategory::Hygiene,
                        subject.clone(),
                        format!(
                            "hardcoded hex color literal `{expr_text}` outside `theme.rs` risks breaking light/dark mode"
                        ),
                    )
                    .with_location(self.rel_file, line)
                    .with_remediation(
                        "Resolve colors from semantic theme roles (`c.theme().color(...)` or kit palette tokens).",
                    ),
                );
            }
        }

        // Determine if this function is an explicit pure delegation forwarder
        // (e.g. `DefaultKit::button(c, id, props, ...)` or `bern_gpui::controls::button(...)`).
        let is_default_forward = is_explicit_default_forward(block);

        // 3. Extract known `*Props` parameters and audit field consumption.
        let props_params = extract_props_params(sig, self.props_registry);
        let mut any_props_consumed = false;

        if !is_default_forward && (domain_id.is_some() || is_surface_entry) {
            for param in &props_params {
                let analysis =
                    analyze_props_param(param, block, self.local_fns, self.local_type_impls);
                if !analysis.consumed.is_empty() || analysis.forwarded_externally {
                    any_props_consumed = true;
                }
                if analysis.forwarded_externally {
                    continue;
                }
                for (field, discard_line) in &analysis.discarded {
                    self.findings.push(
                        AuditFinding::new(
                            "KIT031",
                            AuditSeverity::Defect,
                            AuditCategory::Defect,
                            format!("{subject}({}.{})", param.struct_name, field),
                            format!(
                                "`{}.{}` is explicitly discarded instead of being honored",
                                param.struct_name, field
                            ),
                        )
                        .with_location(self.rel_file, *discard_line)
                        .with_remediation(format!(
                            "Apply `{}.{}` in the rendered element or document why it is unsupported.",
                            param.struct_name, field
                        )),
                    );
                }
                for field in &param.expected_fields {
                    if analysis.discarded.contains_key(field)
                        || analysis.consumed.contains(field)
                        || is_semantically_exempt_props_field(
                            domain_id,
                            &fn_name,
                            &param.struct_name,
                            field,
                        )
                    {
                        continue;
                    }
                    let reason = if analysis.rest_ignored {
                        format!(
                            "`{}.{}` is omitted via `..` destructuring and never consumed",
                            param.struct_name, field
                        )
                    } else {
                        format!(
                            "`{}.{}` is never read in `{}`",
                            param.struct_name, field, fn_name
                        )
                    };
                    self.findings.push(
                        AuditFinding::new(
                            "KIT030",
                            AuditSeverity::Defect,
                            AuditCategory::Defect,
                            format!("{subject}({}.{})", param.struct_name, field),
                            reason,
                        )
                        .with_location(self.rel_file, param.span_line)
                        .with_remediation(format!(
                            "Honor `{}.{}` in the GPUI widget implementation.",
                            param.struct_name, field
                        )),
                    );
                }
            }
        } else {
            any_props_consumed = true;
        }

        // 4. Empty container shell detection (`div().into_any_element()` without consuming props).
        if is_surface_entry
            && !is_default_forward
            && stub_visitor.stubs.is_empty()
            && !props_params.is_empty()
            && !any_props_consumed
            && is_empty_container_shell(block)
        {
            self.findings.push(
                AuditFinding::new(
                    "KIT021",
                    AuditSeverity::Defect,
                    AuditCategory::Defect,
                    subject.clone(),
                    "method returns an empty container shell without consuming props",
                )
                .with_location(self.rel_file, fn_line)
                .with_remediation(
                    "Render the real control with its props or explicitly delegate the domain.",
                ),
            );
        }

        // 5. Interactive control `Control` session registration check.
        if is_surface_entry
            && !is_default_forward
            && INTERACTIVE_CONTROL_METHODS.contains(&fn_name.as_str())
        {
            let mut visited = BTreeSet::new();
            if !block_registers_control(block, self.local_fns, &mut visited) {
                self.findings.push(
                    AuditFinding::new(
                        "KIT040",
                        AuditSeverity::Defect,
                        AuditCategory::Defect,
                        subject,
                        format!(
                            "interactive control `{fn_name}` does not register a session `Control` (breaks `ui.inspect`, `ui.activate`, `ui.edit`, `ui.set_bool`)"
                        ),
                    )
                    .with_location(self.rel_file, fn_line)
                    .with_remediation(
                        "Register a `Control` via `c.list(Control { ... })` or `register_native(...)` during render.",
                    ),
                );
            }
        }
    }
}

/// Detect local machine absolute path leaks in non-test source code.
pub(crate) fn scan_local_path_leaks(
    rel_file: &str,
    source: &str,
    findings: &mut Vec<AuditFinding>,
) {
    // Assemble needle prefixes without embedding raw host path patterns in comments/literals.
    let mac_prefix = concat!("/", "Users", "/");
    let linux_prefix = concat!("/", "home", "/");
    let win_backslash = concat!("C:", "\\", "Users", "\\");
    let win_slash = concat!("C:", "/", "Users", "/");

    let test_ranges = if rel_file.ends_with(".rs") {
        collect_cfg_test_line_ranges(source)
    } else {
        Vec::new()
    };

    for (idx, line) in source.lines().enumerate() {
        let line_no = idx + 1;
        if test_ranges
            .iter()
            .any(|(start, end)| line_no >= *start && line_no <= *end)
        {
            continue;
        }
        for needle in [mac_prefix, linux_prefix, win_backslash, win_slash] {
            if line.contains(needle) {
                findings.push(
                    AuditFinding::new(
                        "HYG001",
                        AuditSeverity::Critical,
                        AuditCategory::Hygiene,
                        rel_file.to_string(),
                        format!(
                            "machine-specific local path prefix `{needle}` leaked in source file"
                        ),
                    )
                    .with_location(rel_file, line_no)
                    .with_remediation("Remove all machine-local paths and use relative paths or workspace-resolved directories."),
                );
                break;
            }
        }
    }
}

fn items_contain_domain_impl(items: &[syn::Item]) -> bool {
    for item in items {
        match item {
            syn::Item::Mod(m) if !has_cfg_test(&m.attrs) => {
                if let Some((_, nested)) = &m.content
                    && items_contain_domain_impl(nested)
                {
                    return true;
                }
            }
            syn::Item::Impl(im) if !has_cfg_test(&im.attrs) => {
                if let Some((_, path, _)) = &im.trait_
                    && let Some(last) = path.segments.last()
                    && find_gpui_kit_domain(&last.ident.to_string()).is_some()
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn collect_cfg_test_line_ranges(source: &str) -> Vec<(usize, usize)> {
    let Ok(parsed) = syn::parse_file(source) else {
        return Vec::new();
    };
    let mut ranges = Vec::new();
    collect_cfg_test_ranges_in_items(&parsed.items, &mut ranges);
    ranges
}

fn collect_cfg_test_ranges_in_items(items: &[syn::Item], out: &mut Vec<(usize, usize)>) {
    for item in items {
        match item {
            syn::Item::Mod(m) => {
                if has_cfg_test(&m.attrs) {
                    let s = m.span();
                    out.push((s.start().line, s.end().line));
                } else if let Some((_, nested)) = &m.content {
                    collect_cfg_test_ranges_in_items(nested, out);
                }
            }
            syn::Item::Fn(f) if has_cfg_test(&f.attrs) => {
                let s = f.span();
                out.push((s.start().line, s.end().line));
            }
            syn::Item::Impl(im) if has_cfg_test(&im.attrs) => {
                let s = im.span();
                out.push((s.start().line, s.end().line));
            }
            _ => {}
        }
    }
}

fn has_cfg_test(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if !attr.path().is_ident("cfg") {
            return false;
        }
        let tokens = attr.meta.to_token_stream().to_string();
        tokens.contains("test")
    })
}

fn relative_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
        .replace('\\', "/")
}

fn collect_macro_idents(stream: TokenStream) -> Vec<(String, Span)> {
    let mut out = Vec::new();
    for tt in stream {
        match tt {
            TokenTree::Ident(id) => out.push((id.to_string(), id.span())),
            TokenTree::Group(group) => out.extend(collect_macro_idents(group.stream())),
            _ => {}
        }
    }
    out
}

fn index_local_fns(
    rel_file: &str,
    items: &[syn::Item],
    out: &mut BTreeMap<String, Vec<LocalFnInfo>>,
    type_impls: &mut BTreeMap<String, Vec<LocalFnInfo>>,
) {
    for item in items {
        match item {
            syn::Item::Fn(item_fn) => {
                if has_cfg_test(&item_fn.attrs) {
                    continue;
                }
                let params = item_fn
                    .sig
                    .inputs
                    .iter()
                    .filter_map(|arg| match arg {
                        syn::FnArg::Typed(pat_type) => {
                            let param_name = pat_ident(&pat_type.pat)?;
                            let ty_name = extract_props_type_name(&pat_type.ty);
                            Some((param_name, ty_name))
                        }
                        syn::FnArg::Receiver(_) => None,
                    })
                    .collect();
                let name = item_fn.sig.ident.to_string();
                out.entry(name.clone()).or_default().push(LocalFnInfo {
                    name,
                    params,
                    block: (*item_fn.block).clone(),
                    rel_file: rel_file.to_string(),
                });
            }
            syn::Item::Mod(item_mod) => {
                if has_cfg_test(&item_mod.attrs) {
                    continue;
                }
                if let Some((_, nested)) = &item_mod.content {
                    index_local_fns(rel_file, nested, out, type_impls);
                }
            }
            syn::Item::Impl(item_impl) => {
                if has_cfg_test(&item_impl.attrs) {
                    continue;
                }
                let self_ty_name = extract_type_short_name(&item_impl.self_ty);
                for impl_item in &item_impl.items {
                    if let syn::ImplItem::Fn(method) = impl_item
                        && !has_cfg_test(&method.attrs)
                    {
                        let params = method
                            .sig
                            .inputs
                            .iter()
                            .filter_map(|arg| match arg {
                                syn::FnArg::Typed(pat_type) => {
                                    let param_name = pat_ident(&pat_type.pat)?;
                                    let ty_name = extract_props_type_name(&pat_type.ty);
                                    Some((param_name, ty_name))
                                }
                                syn::FnArg::Receiver(_) => None,
                            })
                            .collect();
                        let name = method.sig.ident.to_string();
                        let info = LocalFnInfo {
                            name: name.clone(),
                            params,
                            block: method.block.clone(),
                            rel_file: rel_file.to_string(),
                        };
                        if let Some(ty_name) = &self_ty_name {
                            type_impls
                                .entry(ty_name.clone())
                                .or_default()
                                .push(info.clone());
                        }
                        out.entry(name).or_default().push(info);
                    }
                }
            }
            _ => {}
        }
    }
}

fn extract_type_short_name(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(tp) => tp.path.segments.last().map(|seg| seg.ident.to_string()),
        syn::Type::Reference(r) => extract_type_short_name(&r.elem),
        syn::Type::Paren(p) => extract_type_short_name(&p.elem),
        syn::Type::Group(g) => extract_type_short_name(&g.elem),
        _ => None,
    }
}

fn pat_ident(pat: &syn::Pat) -> Option<String> {
    match pat {
        syn::Pat::Ident(id) => Some(id.ident.to_string()),
        syn::Pat::Reference(r) => pat_ident(&r.pat),
        syn::Pat::Paren(p) => pat_ident(&p.pat),
        syn::Pat::Type(t) => pat_ident(&t.pat),
        _ => None,
    }
}

fn extract_props_type_name(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Reference(r) => extract_props_type_name(&r.elem),
        syn::Type::Paren(p) => extract_props_type_name(&p.elem),
        syn::Type::Group(g) => extract_props_type_name(&g.elem),
        syn::Type::Path(tp) => {
            let seg = tp.path.segments.last()?;
            let ident = seg.ident.to_string();
            if ident.ends_with("Props") {
                return Some(ident);
            }
            if matches!(ident.as_str(), "Option" | "Box" | "Rc" | "Arc")
                && let syn::PathArguments::AngleBracketed(args) = &seg.arguments
            {
                for arg in &args.args {
                    if let syn::GenericArgument::Type(inner) = arg
                        && let Some(found) = extract_props_type_name(inner)
                    {
                        return Some(found);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

#[derive(Clone, Debug)]
enum PropsBindingKind {
    Ident(String),
    Destructured(Box<syn::PatStruct>),
}

#[derive(Clone, Debug)]
struct PropsParam {
    struct_name: String,
    expected_fields: Vec<String>,
    binding: PropsBindingKind,
    span_line: usize,
}

fn extract_props_params(sig: &syn::Signature, registry: &PropsSchemaRegistry) -> Vec<PropsParam> {
    let mut out = Vec::new();
    for input in &sig.inputs {
        let syn::FnArg::Typed(pat_type) = input else {
            continue;
        };
        let Some(struct_name) = extract_props_type_name(&pat_type.ty) else {
            continue;
        };
        let Some(fields) = registry.fields_for(&struct_name) else {
            continue;
        };
        let span_line = pat_type.pat.span().start().line;
        if let Some(pat_struct) = unwrap_pat_struct(&pat_type.pat) {
            out.push(PropsParam {
                struct_name,
                expected_fields: fields.to_vec(),
                binding: PropsBindingKind::Destructured(Box::new(pat_struct.clone())),
                span_line,
            });
        } else if let Some(ident) = pat_ident(&pat_type.pat) {
            out.push(PropsParam {
                struct_name,
                expected_fields: fields.to_vec(),
                binding: PropsBindingKind::Ident(ident),
                span_line,
            });
        }
    }
    out
}

fn unwrap_pat_struct(pat: &syn::Pat) -> Option<&syn::PatStruct> {
    match pat {
        syn::Pat::Struct(ps) => Some(ps),
        syn::Pat::Reference(r) => unwrap_pat_struct(&r.pat),
        syn::Pat::Paren(p) => unwrap_pat_struct(&p.pat),
        _ => None,
    }
}

#[derive(Default)]
struct PropsConsumption {
    consumed: BTreeSet<String>,
    discarded: BTreeMap<String, usize>,
    rest_ignored: bool,
    forwarded_externally: bool,
}

fn analyze_props_param(
    param: &PropsParam,
    block: &syn::Block,
    local_fns: &BTreeMap<String, Vec<LocalFnInfo>>,
    local_type_impls: &BTreeMap<String, Vec<LocalFnInfo>>,
) -> PropsConsumption {
    let mut result = PropsConsumption::default();
    match &param.binding {
        PropsBindingKind::Destructured(pat_struct) => {
            analyze_pat_struct_consumption(pat_struct, block, &mut result);
        }
        PropsBindingKind::Ident(var_name) => {
            let mut visited = BTreeSet::new();
            let chain = [var_name.as_str()];
            analyze_ident_props_in_block(
                &chain,
                &param.struct_name,
                block,
                local_fns,
                local_type_impls,
                &mut visited,
                &mut result,
            );
        }
    }
    result
}

fn analyze_pat_struct_consumption(
    pat_struct: &syn::PatStruct,
    block: &syn::Block,
    result: &mut PropsConsumption,
) {
    if pat_struct.rest.is_some() {
        result.rest_ignored = true;
    }
    let mut bound_locals: Vec<(String, String, usize)> = Vec::new();
    for fp in &pat_struct.fields {
        let field_name = match &fp.member {
            syn::Member::Named(id) => id.to_string(),
            syn::Member::Unnamed(idx) => idx.index.to_string(),
        };
        let line = fp.span().start().line;
        match &*fp.pat {
            syn::Pat::Wild(_) => {
                result.discarded.insert(field_name, line);
            }
            syn::Pat::Ident(id) => {
                let local = id.ident.to_string();
                if local.starts_with('_') {
                    result.discarded.insert(field_name, line);
                } else {
                    bound_locals.push((field_name, local, line));
                }
            }
            _ => {
                // Complex nested pattern (tuple/struct/slice) actively unpacks the field.
                result.consumed.insert(field_name);
            }
        }
    }

    if !bound_locals.is_empty() {
        let mut usage = LocalUsageVisitor::default();
        usage.visit_block(block);
        for (field_name, local, line) in bound_locals {
            if usage.used_idents.contains(&local) {
                result.consumed.insert(field_name);
            } else if let Some(discard_line) = usage.discarded_idents.get(&local) {
                result.discarded.insert(field_name, *discard_line);
            } else {
                // Bound but never read anywhere in body.
                result.discarded.insert(field_name, line);
            }
        }
    }
}

fn analyze_ident_props_in_block(
    var_chain: &[&str],
    struct_name: &str,
    block: &syn::Block,
    local_fns: &BTreeMap<String, Vec<LocalFnInfo>>,
    local_type_impls: &BTreeMap<String, Vec<LocalFnInfo>>,
    visited_fns: &mut BTreeSet<String>,
    result: &mut PropsConsumption,
) {
    let mut visitor = PropsIdentVisitor {
        var_chain,
        consumed: &mut result.consumed,
        discarded: &mut result.discarded,
        rest_ignored: &mut result.rest_ignored,
        forwarded_calls: Vec::new(),
        destructured_pats: Vec::new(),
        alias_vars: Vec::new(),
        stored_in_structs: Vec::new(),
    };
    visitor.visit_block(block);

    let destructured_pats = std::mem::take(&mut visitor.destructured_pats);
    let forwarded_calls = std::mem::take(&mut visitor.forwarded_calls);
    let alias_vars = std::mem::take(&mut visitor.alias_vars);
    let stored_in_structs = std::mem::take(&mut visitor.stored_in_structs);

    for pat_struct in destructured_pats {
        analyze_pat_struct_consumption(&pat_struct, block, result);
    }

    for alias in alias_vars {
        let alias_key = format!("alias:{}->{}", var_chain.join("."), alias);
        if visited_fns.insert(alias_key) {
            let next_chain = [alias.as_str()];
            analyze_ident_props_in_block(
                &next_chain,
                struct_name,
                block,
                local_fns,
                local_type_impls,
                visited_fns,
                result,
            );
        }
    }

    for (target_struct, field_name) in stored_in_structs {
        if let Some(methods) = local_type_impls.get(&target_struct) {
            for method in methods {
                let visit_key = format!(
                    "struct:{}::{}::{}#{}",
                    method.rel_file, target_struct, method.name, field_name
                );
                if !visited_fns.insert(visit_key) {
                    continue;
                }
                let next_chain = ["self", field_name.as_str()];
                analyze_ident_props_in_block(
                    &next_chain,
                    struct_name,
                    &method.block,
                    local_fns,
                    local_type_impls,
                    visited_fns,
                    result,
                );
            }
        }
    }

    for (callee_path, arg_index) in forwarded_calls {
        if is_default_kit_path(&callee_path) {
            result.forwarded_externally = true;
            return;
        }
        let short_name = callee_path
            .rsplit("::")
            .next()
            .unwrap_or(&callee_path)
            .to_string();
        if let Some(candidates) = local_fns.get(&short_name) {
            for candidate in candidates {
                let visit_key = format!("{}::{}", candidate.rel_file, candidate.name);
                if !visited_fns.insert(visit_key) {
                    continue;
                }
                if let Some((param_name, param_ty)) = candidate.params.get(arg_index)
                    && param_ty.as_deref().is_none_or(|ty| ty == struct_name)
                {
                    let next_chain = [param_name.as_str()];
                    analyze_ident_props_in_block(
                        &next_chain,
                        struct_name,
                        &candidate.block,
                        local_fns,
                        local_type_impls,
                        visited_fns,
                        result,
                    );
                }
            }
        } else if callee_path.contains("::") {
            // Forwarded to an external crate helper function.
            result.forwarded_externally = true;
        }
    }
}

struct PropsIdentVisitor<'a> {
    var_chain: &'a [&'a str],
    consumed: &'a mut BTreeSet<String>,
    discarded: &'a mut BTreeMap<String, usize>,
    rest_ignored: &'a mut bool,
    forwarded_calls: Vec<(String, usize)>,
    destructured_pats: Vec<syn::PatStruct>,
    alias_vars: Vec<String>,
    stored_in_structs: Vec<(String, String)>,
}

impl<'ast> Visit<'ast> for PropsIdentVisitor<'_> {
    fn visit_local(&mut self, local: &'ast syn::Local) {
        // Detect `let _ = props.field;` or `let _ = props;`
        if matches!(&local.pat, syn::Pat::Wild(_))
            && let Some(init) = &local.init
        {
            if let Some((field, line)) = extract_field_on_chain(&init.expr, self.var_chain) {
                self.discarded.insert(field, line);
                return;
            }
            if is_var_chain(&init.expr, self.var_chain) {
                return;
            }
        }

        // Detect `let XxxProps { a, b: _, .. } = props;`
        if let Some(init) = &local.init
            && is_var_chain(&init.expr, self.var_chain)
        {
            if let Some(pat_struct) = unwrap_pat_struct(&local.pat) {
                self.destructured_pats.push(pat_struct.clone());
                return;
            }
            if let Some(alias) = pat_ident(&local.pat)
                && !alias.starts_with('_')
            {
                self.alias_vars.push(alias);
                return;
            }
        }

        syn::visit::visit_local(self, local);
    }

    fn visit_expr_assign(&mut self, assign: &'ast syn::ExprAssign) {
        // Detect `_ = props.field;`
        if matches!(&*assign.left, syn::Expr::Infer(_)) {
            if let Some((field, line)) = extract_field_on_chain(&assign.right, self.var_chain) {
                self.discarded.insert(field, line);
                return;
            }
            if is_var_chain(&assign.right, self.var_chain) {
                return;
            }
        }
        syn::visit::visit_expr_assign(self, assign);
    }

    fn visit_expr_field(&mut self, node: &'ast syn::ExprField) {
        if is_var_chain(&node.base, self.var_chain)
            && let syn::Member::Named(id) = &node.member
        {
            self.consumed.insert(id.to_string());
        }
        syn::visit::visit_expr_field(self, node);
    }

    fn visit_expr_struct(&mut self, node: &'ast syn::ExprStruct) {
        if let Some(target_struct) = node.path.segments.last().map(|s| s.ident.to_string()) {
            for field in &node.fields {
                if (is_var_chain(&field.expr, self.var_chain)
                    || struct_update_rest_uses_chain(&field.expr, self.var_chain))
                    && let syn::Member::Named(field_id) = &field.member
                {
                    self.stored_in_structs
                        .push((target_struct.clone(), field_id.to_string()));
                }
            }
        }
        syn::visit::visit_expr_struct(self, node);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        scan_macro_tokens_for_chain_fields(mac.tokens.clone(), self.var_chain, self.consumed);
        syn::visit::visit_macro(self, mac);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        let callee_path = expr_path_string(&call.func);
        // Ignore `drop(props.field)` / `drop(props)` as discard rather than consumption.
        if callee_path.as_deref() == Some("drop")
            || callee_path.as_deref() == Some("std::mem::drop")
        {
            for arg in &call.args {
                if let Some((field, line)) = extract_field_on_chain(arg, self.var_chain) {
                    self.discarded.insert(field, line);
                }
            }
            return;
        }

        if let Some(callee) = callee_path {
            for (idx, arg) in call.args.iter().enumerate() {
                if is_var_chain(arg, self.var_chain) {
                    self.forwarded_calls.push((callee.clone(), idx));
                }
            }
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let method_name = call.method.to_string();
        for (idx, arg) in call.args.iter().enumerate() {
            if is_var_chain(arg, self.var_chain) {
                self.forwarded_calls.push((method_name.clone(), idx));
            }
        }
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_match(&mut self, node: &'ast syn::ExprMatch) {
        if is_var_chain(&node.expr, self.var_chain) {
            for arm in &node.arms {
                if let Some(pat_struct) = unwrap_pat_struct(&arm.pat) {
                    self.destructured_pats.push(pat_struct.clone());
                    if pat_struct.rest.is_some() {
                        *self.rest_ignored = true;
                    }
                }
            }
        }
        syn::visit::visit_expr_match(self, node);
    }
}

#[derive(Default)]
struct LocalUsageVisitor {
    used_idents: BTreeSet<String>,
    discarded_idents: BTreeMap<String, usize>,
}

impl<'ast> Visit<'ast> for LocalUsageVisitor {
    fn visit_local(&mut self, local: &'ast syn::Local) {
        if matches!(&local.pat, syn::Pat::Wild(_))
            && let Some(init) = &local.init
            && let Some((name, line)) = simple_ident_expr(&init.expr)
        {
            self.discarded_idents.insert(name, line);
            return;
        }
        syn::visit::visit_local(self, local);
    }

    fn visit_expr_assign(&mut self, assign: &'ast syn::ExprAssign) {
        if matches!(&*assign.left, syn::Expr::Infer(_))
            && let Some((name, line)) = simple_ident_expr(&assign.right)
        {
            self.discarded_idents.insert(name, line);
            return;
        }
        syn::visit::visit_expr_assign(self, assign);
    }

    fn visit_expr_path(&mut self, path: &'ast syn::ExprPath) {
        if path.qself.is_none()
            && path.path.segments.len() == 1
            && let Some(seg) = path.path.segments.first()
        {
            self.used_idents.insert(seg.ident.to_string());
        }
        syn::visit::visit_expr_path(self, path);
    }
}

fn simple_ident_expr(expr: &syn::Expr) -> Option<(String, usize)> {
    match expr {
        syn::Expr::Reference(r) => simple_ident_expr(&r.expr),
        syn::Expr::Paren(p) => simple_ident_expr(&p.expr),
        syn::Expr::Path(p) if p.qself.is_none() && p.path.segments.len() == 1 => {
            let seg = p.path.segments.first()?;
            Some((seg.ident.to_string(), seg.ident.span().start().line))
        }
        _ => None,
    }
}

fn extract_field_on_chain(expr: &syn::Expr, var_chain: &[&str]) -> Option<(String, usize)> {
    match expr {
        syn::Expr::Reference(r) => extract_field_on_chain(&r.expr, var_chain),
        syn::Expr::Paren(p) => extract_field_on_chain(&p.expr, var_chain),
        syn::Expr::Field(f) => {
            if is_var_chain(&f.base, var_chain)
                && let syn::Member::Named(id) = &f.member
            {
                return Some((id.to_string(), id.span().start().line));
            }
            None
        }
        _ => None,
    }
}

/// Returns true when an expression is a struct update literal (`FooProps { a, ..props }`)
/// whose `rest` expression spreads `var_chain`.
fn struct_update_rest_uses_chain(expr: &syn::Expr, var_chain: &[&str]) -> bool {
    match expr {
        syn::Expr::Reference(r) => struct_update_rest_uses_chain(&r.expr, var_chain),
        syn::Expr::Paren(p) => struct_update_rest_uses_chain(&p.expr, var_chain),
        syn::Expr::Struct(st) => st
            .rest
            .as_deref()
            .is_some_and(|rest| is_var_chain(rest, var_chain)),
        _ => false,
    }
}

/// Scan macro token streams (such as `format!("{}#open", c.key(props.id))`) for
/// `<var_chain>.<field>` field accesses that `syn::visit::Visit` does not expand.
fn scan_macro_tokens_for_chain_fields(
    stream: TokenStream,
    var_chain: &[&str],
    consumed: &mut BTreeSet<String>,
) {
    if var_chain.is_empty() {
        return;
    }
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for tt in &tokens {
        if let TokenTree::Group(group) = tt {
            scan_macro_tokens_for_chain_fields(group.stream(), var_chain, consumed);
        }
    }
    // Look for exact sequence: var_chain[0] '.' var_chain[1] ... '.' <field_ident>
    let needed = var_chain.len() * 2 + 1;
    if tokens.len() < needed {
        return;
    }
    for start in 0..=(tokens.len() - needed) {
        let mut matched = true;
        for (idx, seg) in var_chain.iter().enumerate() {
            let ident_pos = start + idx * 2;
            let dot_pos = ident_pos + 1;
            let ok_ident = matches!(&tokens[ident_pos], TokenTree::Ident(id) if id == seg);
            let ok_dot = matches!(&tokens[dot_pos], TokenTree::Punct(p) if p.as_char() == '.');
            if !ok_ident || !ok_dot {
                matched = false;
                break;
            }
        }
        if matched && let TokenTree::Ident(field_id) = &tokens[start + var_chain.len() * 2] {
            consumed.insert(field_id.to_string());
        }
    }
}

/// Props fields intentionally unused by a specific trait method because of IR
/// semantics or cross-method context propagation.
fn is_semantically_exempt_props_field(
    domain_id: Option<&str>,
    fn_name: &str,
    struct_name: &str,
    field: &str,
) -> bool {
    // Controlled text inputs (`TextInput(current:)`) forbid `submit: clear` and
    // `clear_key` at IR validation time (`bern-ir/src/spec.rs`).
    if matches!(domain_id, Some("controls") | None)
        && fn_name == "text_input_controlled"
        && struct_name == "InputProps"
        && matches!(field, "clear_on_submit" | "clear_key")
    {
        return true;
    }
    // `FormProps.{row_height, padding_x, padding_y}` are propagated to child
    // sections via `c.in_form(form)` and consumed by `FormKit::section`.
    if matches!(domain_id, Some("form") | None)
        && fn_name == "form"
        && struct_name == "FormProps"
        && matches!(field, "row_height" | "padding_x" | "padding_y")
    {
        return true;
    }
    false
}

fn is_var_chain(expr: &syn::Expr, var_chain: &[&str]) -> bool {
    match expr {
        syn::Expr::Reference(r) => is_var_chain(&r.expr, var_chain),
        syn::Expr::Paren(p) => is_var_chain(&p.expr, var_chain),
        syn::Expr::Unary(u) if matches!(u.op, syn::UnOp::Deref(_)) => {
            is_var_chain(&u.expr, var_chain)
        }
        syn::Expr::MethodCall(mc)
            if mc.args.is_empty()
                && matches!(mc.method.to_string().as_str(), "clone" | "as_ref") =>
        {
            is_var_chain(&mc.receiver, var_chain)
        }
        syn::Expr::Path(p) => {
            var_chain.len() == 1
                && p.qself.is_none()
                && p.path.segments.len() == 1
                && p.path
                    .segments
                    .first()
                    .is_some_and(|seg| seg.ident == var_chain[0])
        }
        syn::Expr::Field(f) => {
            if var_chain.len() < 2 {
                return false;
            }
            let Some((last, prefix)) = var_chain.split_last() else {
                return false;
            };
            matches!(&f.member, syn::Member::Named(id) if id == last)
                && is_var_chain(&f.base, prefix)
        }
        _ => false,
    }
}

fn expr_path_string(expr: &syn::Expr) -> Option<String> {
    match expr {
        syn::Expr::Path(p) => {
            let mut parts = Vec::new();
            if let Some(qself) = &p.qself {
                parts.push(qself.ty.to_token_stream().to_string().replace(' ', ""));
            }
            for seg in &p.path.segments {
                parts.push(seg.ident.to_string());
            }
            Some(parts.join("::"))
        }
        syn::Expr::Paren(p) => expr_path_string(&p.expr),
        _ => None,
    }
}

fn is_default_kit_path(path: &str) -> bool {
    path.contains("DefaultKit")
        || path.contains("bern_gpui::controls::")
        || path.contains("bern_gpui::content::")
        || path.contains("bern_gpui::layout::")
        || path.contains("bern_gpui::navigation::")
        || path.contains("bern_gpui::overlay::")
        || path.contains("bern_gpui::menus::")
        || path.contains("bern_gpui::search::")
        || path.contains("bern_gpui::table::")
        || path.contains("bern_gpui::form::")
        || path.contains("bern_gpui::behaviors::")
        || path.contains("bern_gpui::extra::")
        || path.contains("bern_gpui::chrome::")
        || path.contains("bern_gpui::kit::Default")
}

/// Returns true when the function body is a pure forwarding call to `DefaultKit`
/// or `bern_gpui`'s built-in widget implementation.
fn is_explicit_default_forward(block: &syn::Block) -> bool {
    if block.stmts.len() != 1 {
        return false;
    }
    let expr = match &block.stmts[0] {
        syn::Stmt::Expr(expr, _) => expr,
        _ => return false,
    };
    let expr = match expr {
        syn::Expr::Return(ret) => match &ret.expr {
            Some(inner) => inner,
            None => return false,
        },
        other => other,
    };
    match expr {
        syn::Expr::Call(call) => {
            expr_path_string(&call.func).is_some_and(|path| is_default_kit_path(&path))
        }
        syn::Expr::MethodCall(mc) => {
            let recv = mc.receiver.to_token_stream().to_string();
            recv.contains("DefaultKit") || recv.contains("default_kit")
        }
        _ => false,
    }
}

/// Detect empty container stub implementations like `div().into_any_element()`.
fn is_empty_container_shell(block: &syn::Block) -> bool {
    let mut non_discard_exprs = Vec::new();
    for stmt in &block.stmts {
        match stmt {
            syn::Stmt::Local(local) if matches!(&local.pat, syn::Pat::Wild(_)) => {}
            syn::Stmt::Expr(expr, _) => non_discard_exprs.push(expr),
            _ => return false,
        }
    }
    if non_discard_exprs.len() != 1 {
        return false;
    }
    let normalized = non_discard_exprs[0]
        .to_token_stream()
        .to_string()
        .replace(' ', "");
    matches!(
        normalized.as_str(),
        "div().into_any_element()"
            | "gpui::div().into_any_element()"
            | "div().into_element()"
            | "gpui::div().into_element()"
            | "Empty.into_any_element()"
            | "gpui::Empty.into_any_element()"
            | "return div().into_any_element()"
            | "returndiv().into_any_element()"
    )
}

#[derive(Default)]
struct StubVisitor {
    stubs: Vec<(String, usize)>,
}

impl<'ast> Visit<'ast> for StubVisitor {
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        let Some(last) = mac.path.segments.last() else {
            return;
        };
        let name = last.ident.to_string();
        let line = last.ident.span().start().line;
        if name == "todo" || name == "unimplemented" {
            self.stubs.push((format!("{name}!()"), line));
        } else if name == "panic" {
            let tokens_lower = mac.tokens.to_string().to_ascii_lowercase();
            if tokens_lower.contains("not implemented")
                || tokens_lower.contains("unimplemented")
                || tokens_lower.contains("todo")
            {
                self.stubs
                    .push(("panic!(\"not implemented\")".into(), line));
            }
        }
    }
}

#[derive(Default)]
struct HardcodedColorVisitor {
    hits: Vec<(String, usize)>,
}

impl<'ast> Visit<'ast> for HardcodedColorVisitor {
    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let Some(path) = expr_path_string(&call.func) {
            let short = path.rsplit("::").next().unwrap_or(&path);
            if matches!(short, "rgb" | "rgba")
                && let Some(first_arg) = call.args.first()
                && is_hex_or_int_literal(first_arg)
            {
                let line = call.func.span().start().line;
                let text = call.to_token_stream().to_string().replace(" ", "");
                self.hits.push((text, line));
            }
        }
        syn::visit::visit_expr_call(self, call);
    }
}

fn is_hex_or_int_literal(expr: &syn::Expr) -> bool {
    match expr {
        syn::Expr::Lit(lit) => matches!(lit.lit, syn::Lit::Int(_)),
        syn::Expr::Paren(p) => is_hex_or_int_literal(&p.expr),
        _ => false,
    }
}

/// Check whether `block` (or any local helper it calls) registers a session `Control`.
fn block_registers_control(
    block: &syn::Block,
    local_fns: &BTreeMap<String, Vec<LocalFnInfo>>,
    visited: &mut BTreeSet<String>,
) -> bool {
    let mut visitor = ControlRegVisitor::default();
    visitor.visit_block(block);
    if visitor.registered {
        return true;
    }
    for callee in visitor.called_names {
        if let Some(candidates) = local_fns.get(&callee) {
            for candidate in candidates {
                let key = format!("{}::{}", candidate.rel_file, candidate.name);
                if visited.insert(key)
                    && block_registers_control(&candidate.block, local_fns, visited)
                {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Default)]
struct ControlRegVisitor {
    registered: bool,
    called_names: BTreeSet<String>,
}

impl<'ast> Visit<'ast> for ControlRegVisitor {
    fn visit_expr_struct(&mut self, node: &'ast syn::ExprStruct) {
        if let Some(last) = node.path.segments.last()
            && last.ident == "Control"
        {
            self.registered = true;
        }
        syn::visit::visit_expr_struct(self, node);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let name = call.method.to_string();
        if matches!(
            name.as_str(),
            "list" | "register_control" | "register_native" | "register_interactive"
        ) {
            // Confirm it touches a control/session registration or passes Control/Actions.
            let args_str = call.args.to_token_stream().to_string();
            if name != "list"
                || args_str.contains("Control")
                || args_str.contains("Actions")
                || args_str.contains("target")
                || call
                    .receiver
                    .to_token_stream()
                    .to_string()
                    .trim()
                    .ends_with('c')
                || call.receiver.to_token_stream().to_string().contains("ctx")
                || call
                    .receiver
                    .to_token_stream()
                    .to_string()
                    .contains("session")
            {
                self.registered = true;
            }
        } else {
            self.called_names.insert(name);
        }
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let Some(path) = expr_path_string(&call.func) {
            let short = path.rsplit("::").next().unwrap_or(&path);
            if matches!(
                short,
                "register_native" | "register_control" | "list_control" | "register_interactive"
            ) || is_default_kit_path(&path)
            {
                self.registered = true;
            } else {
                self.called_names.insert(short.to_string());
            }
        }
        syn::visit::visit_expr_call(self, call);
    }
}
