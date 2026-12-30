//! Expansion of `#[bern::protocol]` modules.

use crate::descriptor;
use crate::values;
use bern_syntax::{
    FileError, ProtocolItem, is_bern_attr, parse_protocol_args, parse_protocol_from_file,
};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use syn::Item;

fn resolve_local_file(span: Span) -> Option<PathBuf> {
    let path = span.local_file()?;
    if path.is_absolute() {
        return Some(bern_syntax::canonical_path(&path));
    }
    if path.exists()
        && let Ok(cwd) = std::env::current_dir()
    {
        return Some(bern_syntax::canonical_path(&cwd.join(&path)));
    }
    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let joined = PathBuf::from(manifest_dir).join(&path);
        if joined.exists() {
            return Some(bern_syntax::canonical_path(&joined));
        }
    }
    std::env::current_dir()
        .ok()
        .map(|cwd| bern_syntax::canonical_path(&cwd.join(&path)))
}

fn format_file_error(err: FileError, root_file: Option<&Path>, fallback_span: Span) -> syn::Error {
    let Some(err_path) = err.path.as_deref() else {
        return err.error;
    };
    if root_file.is_some_and(|root| root == err_path) {
        return err.error;
    }
    let display = root_file
        .and_then(Path::parent)
        .and_then(|dir| err_path.strip_prefix(dir).ok())
        .map(|rel| rel.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| err_path.display().to_string());
    let anchor = err.anchor.unwrap_or(fallback_span);
    let mut combined: Option<syn::Error> = None;
    for one in err.error {
        let start = one.span().start();
        let message = if start.line > 0 {
            format!("{display}:{}:{}: {one}", start.line, start.column + 1)
        } else {
            format!("{display}: {one}")
        };
        let mapped = syn::Error::new(anchor, message);
        match &mut combined {
            Some(first) => first.combine(mapped),
            None => combined = Some(mapped),
        }
    }
    combined.unwrap_or_else(|| syn::Error::new(anchor, display))
}

/// Widen private / narrower-than-root submodule visibility at nesting depth >= 1
/// inside the protocol module so the protocol root (`Engine`, `Client`, `Adapter`,
/// `calls`, `emit`) can reference items declared inside nested private submodules
/// without exposing those submodules outside the protocol module.
fn protocol_submodule_vis(vis: &syn::Visibility, depth: usize) -> syn::Visibility {
    if depth == 0 {
        return vis.clone();
    }
    let needs_widen = match vis {
        syn::Visibility::Inherited => true,
        syn::Visibility::Public(_) => false,
        syn::Visibility::Restricted(restricted) => {
            if restricted.path.leading_colon.is_some() {
                false
            } else {
                let segments: Vec<String> = restricted
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect();
                if segments.as_slice() == ["self"] {
                    true
                } else if segments.iter().all(|s| s == "super") {
                    segments.len() < depth
                } else {
                    false
                }
            }
        }
    };
    if !needs_widen {
        return vis.clone();
    }
    if depth == 1 {
        syn::parse_quote!(pub(super))
    } else {
        let supers = std::iter::repeat_n(quote!(super), depth);
        syn::parse_quote!(pub(in #(#supers)::*))
    }
}

fn expand_protocol_items(items: &[Item], depth: usize) -> syn::Result<Vec<TokenStream>> {
    let mut kept = Vec::new();
    for item in items {
        match item {
            Item::Mod(sub) => {
                let Some((_, children)) = &sub.content else {
                    continue;
                };
                let has_erased_events = children.iter().any(|child| {
                    matches!(
                        child,
                        Item::Trait(item_trait)
                            if item_trait.attrs.iter().any(|attr| is_bern_attr(attr, "events"))
                    )
                });
                let allow_unused = has_erased_events.then(|| quote!(#![allow(unused_imports)]));
                let inner_kept = expand_protocol_items(children, depth + 1)?;
                let outer_attrs: Vec<_> = sub
                    .attrs
                    .iter()
                    .filter(|attr| {
                        matches!(attr.style, syn::AttrStyle::Outer) && !attr.path().is_ident("path")
                    })
                    .collect();
                let inner_attrs: Vec<_> = sub
                    .attrs
                    .iter()
                    .filter(|attr| matches!(attr.style, syn::AttrStyle::Inner(_)))
                    .collect();
                let sub_vis = protocol_submodule_vis(&sub.vis, depth);
                let sub_ident = &sub.ident;
                kept.push(quote! {
                    #(#outer_attrs)*
                    #sub_vis mod #sub_ident {
                        #allow_unused
                        #(#inner_attrs)*
                        #(#inner_kept)*
                    }
                });
            }
            Item::Enum(syn::ItemEnum { attrs, .. })
            | Item::Struct(syn::ItemStruct { attrs, .. })
                if attrs.iter().any(|attr| is_bern_attr(attr, "value")) =>
            {
                let value = bern_syntax::parse_value(&{
                    let mut copy = item.clone();
                    if let Item::Enum(e) = &mut copy {
                        e.attrs.retain(|attr| !is_bern_attr(attr, "value"));
                    }
                    if let Item::Struct(s) = &mut copy {
                        s.attrs.retain(|attr| !is_bern_attr(attr, "value"));
                    }
                    copy
                })?;
                let cleaned = values::clean_item(item);
                let impls = values::impls(&value, &values::visibility(item));
                kept.push(quote!(#cleaned #impls));
            }
            Item::Struct(item_struct)
                if item_struct
                    .attrs
                    .iter()
                    .any(|attr| is_bern_attr(attr, "state")) =>
            {
                let mut cleaned = item_struct.clone();
                cleaned.attrs.retain(|attr| !is_bern_attr(attr, "state"));
                values::strip_content(&mut cleaned.fields);
                kept.push(quote! {
                    #[derive(Clone, Debug, PartialEq)]
                    #cleaned
                });
            }
            Item::Trait(item_trait)
                if item_trait
                    .attrs
                    .iter()
                    .any(|attr| is_bern_attr(attr, "commands")) =>
            {
                let mut cleaned = item_trait.clone();
                cleaned.attrs.retain(|attr| !is_bern_attr(attr, "commands"));
                for trait_item in &mut cleaned.items {
                    if let syn::TraitItem::Fn(method) = trait_item {
                        method.attrs.retain(|attr| {
                            !is_bern_attr(attr, "errors")
                                && !is_bern_attr(attr, "idempotent")
                                && !is_bern_attr(attr, "on")
                        });
                    }
                }
                kept.push(quote!(#cleaned));
            }
            // Events are emitted through the generated `emit` functions;
            // the trait itself only declares them.
            Item::Trait(item_trait)
                if item_trait
                    .attrs
                    .iter()
                    .any(|attr| is_bern_attr(attr, "events")) => {}
            Item::Trait(item_trait)
                if item_trait
                    .attrs
                    .iter()
                    .any(|attr| is_bern_attr(attr, "queries")) =>
            {
                let mut cleaned = item_trait.clone();
                cleaned.attrs.retain(|attr| !is_bern_attr(attr, "queries"));
                for trait_item in &mut cleaned.items {
                    if let syn::TraitItem::Fn(method) = trait_item {
                        method.attrs.retain(|attr| {
                            !is_bern_attr(attr, "errors") && !is_bern_attr(attr, "reads")
                        });
                    }
                }
                kept.push(quote!(#cleaned));
            }
            other => kept.push(quote!(#other)),
        }
    }
    Ok(kept)
}

fn qualify_item_path(
    module_path: &[syn::Ident],
    ident: &syn::Ident,
    in_child_mod: bool,
) -> TokenStream {
    if module_path.is_empty() {
        quote!(#ident)
    } else if in_child_mod {
        quote!(super::#(#module_path)::*::#ident)
    } else {
        quote!(self::#(#module_path)::*::#ident)
    }
}

fn find_in_use_tree(
    tree: &syn::UseTree,
    target: &str,
    prefix: &mut Vec<syn::Ident>,
) -> Option<Vec<syn::Ident>> {
    match tree {
        syn::UseTree::Path(path) => {
            prefix.push(path.ident.clone());
            let found = find_in_use_tree(&path.tree, target, prefix);
            prefix.pop();
            found
        }
        syn::UseTree::Name(name) => {
            if name.ident == target {
                let mut full = prefix.clone();
                full.push(name.ident.clone());
                Some(full)
            } else {
                None
            }
        }
        syn::UseTree::Rename(rename) => {
            if rename.rename == target {
                let mut full = prefix.clone();
                full.push(rename.ident.clone());
                Some(full)
            } else {
                None
            }
        }
        syn::UseTree::Group(group) => group
            .items
            .iter()
            .find_map(|item| find_in_use_tree(item, target, prefix)),
        syn::UseTree::Glob(_) => None,
    }
}

fn resolve_imported_from_submodule(
    name: &str,
    owner_mod: &[syn::Ident],
    protocol: &ProtocolItem,
    in_child_mod: bool,
) -> Option<TokenStream> {
    if owner_mod.is_empty() {
        return None;
    }
    let str_mod: Vec<String> = owner_mod.iter().map(ToString::to_string).collect();
    let uses = protocol.submodule_uses.get(&str_mod)?;
    for item_use in uses {
        let mut prefix = Vec::new();
        if let Some(segments) = find_in_use_tree(&item_use.tree, name, &mut prefix) {
            if item_use.leading_colon.is_some() {
                return Some(quote!(::#(#segments)::*));
            }
            let first = segments
                .first()
                .map(ToString::to_string)
                .unwrap_or_default();
            if first == "crate" {
                return Some(quote!(#(#segments)::*));
            }
            if first == "self" || first == "super" {
                let mut base: Vec<syn::Ident> = owner_mod.to_vec();
                let mut idx = 0usize;
                let mut extra_supers = 0usize;
                if first == "self" {
                    idx = 1;
                }
                while idx < segments.len() && segments[idx] == "super" {
                    if base.pop().is_none() {
                        extra_supers += 1;
                    }
                    idx += 1;
                }
                let tail = &segments[idx..];
                if extra_supers > 0 {
                    let supers = std::iter::repeat_n(
                        quote!(super),
                        extra_supers + usize::from(in_child_mod),
                    );
                    return Some(quote!(#(#supers)::*::#(#tail)::*));
                }
                if base.is_empty() {
                    if in_child_mod {
                        return Some(quote!(super::#(#tail)::*));
                    }
                    return Some(quote!(self::#(#tail)::*));
                }
                if in_child_mod {
                    return Some(quote!(super::#(#base)::*::#(#tail)::*));
                }
                return Some(quote!(self::#(#base)::*::#(#tail)::*));
            }
            return Some(quote!(#(#segments)::*));
        }
    }
    None
}

fn resolve_syn_type(
    ty: &syn::Type,
    owner_mod: &[syn::Ident],
    value_paths: &BTreeMap<String, Vec<syn::Ident>>,
    protocol: &ProtocolItem,
    in_child_mod: bool,
) -> TokenStream {
    match ty {
        syn::Type::Tuple(tuple) if tuple.elems.is_empty() => quote!(()),
        syn::Type::Paren(inner) => {
            resolve_syn_type(&inner.elem, owner_mod, value_paths, protocol, in_child_mod)
        }
        syn::Type::Path(path) if path.qself.is_none() => {
            let last = path.path.segments.last().unwrap();
            let name = last.ident.to_string();
            let single = path.path.segments.len() == 1;
            if matches!(name.as_str(), "Option" | "Vec")
                && let syn::PathArguments::AngleBracketed(args) = &last.arguments
                && let Some(syn::GenericArgument::Type(inner)) = args.args.first()
            {
                let inner_tokens =
                    resolve_syn_type(inner, owner_mod, value_paths, protocol, in_child_mod);
                let mut prefix_segments = path.path.segments.clone();
                prefix_segments.pop();
                if prefix_segments.is_empty() {
                    let ident = &last.ident;
                    return quote!(#ident<#inner_tokens>);
                }
                let leading = &path.path.leading_colon;
                let prefix_iter = prefix_segments.iter();
                let ident = &last.ident;
                return quote!(#leading #(#prefix_iter)::*::#ident<#inner_tokens>);
            }
            if single {
                match name.as_str() {
                    "bool" | "i64" | "f64" | "String" => return quote!(#ty),
                    "MediaSource" => return quote!(::bern::prelude::MediaSource),
                    "CalendarDate" => return quote!(::bern::prelude::CalendarDate),
                    _ => {}
                }
                if let Some(mod_path) = value_paths.get(&name) {
                    return qualify_item_path(mod_path, &last.ident, in_child_mod);
                }
                if let Some(resolved) =
                    resolve_imported_from_submodule(&name, owner_mod, protocol, in_child_mod)
                {
                    return resolved;
                }
                return quote!(#ty);
            }
            if let Some(mod_path) = value_paths.get(&name) {
                return qualify_item_path(mod_path, &last.ident, in_child_mod);
            }
            quote!(#ty)
        }
        other => quote!(#other),
    }
}

pub fn expand(args: TokenStream, item: TokenStream) -> syn::Result<TokenStream> {
    let mut items = vec![Item::Mod(syn::parse2(item)?)];
    let build_modules = crate::config::build_modules()?;
    build_modules.items(&mut items)?;
    let Some(Item::Mod(module)) = items.pop() else {
        return Ok(crate::config::track_build());
    };
    let span = module.ident.span();
    let root_file = resolve_local_file(span);
    let args = parse_protocol_args(args, Span::call_site())?;
    let protocol = parse_protocol_from_file(args, module, root_file.as_deref(), &build_modules)
        .map_err(|err| format_file_error(err, root_file.as_deref(), span))?;
    let languages = crate::config::languages().map_err(|message| syn::Error::new(span, message))?;
    let optional =
        crate::config::optional_modules().map_err(|message| syn::Error::new(span, message))?;
    for value in &protocol.values {
        if let bern_syntax::ValueKind::Enum(variants) = &value.kind {
            for variant in variants {
                if let Some(label) = &variant.label {
                    values::check_label(label, languages.as_ref()).map_err(|err| {
                        let file_err = match value
                            .source_file
                            .as_ref()
                            .and_then(|p| protocol.file_anchors.get(p).copied())
                        {
                            Some(anchor) => {
                                FileError::with_anchor(value.source_file.clone(), anchor, err)
                            }
                            None => FileError::new(value.source_file.clone(), err),
                        };
                        format_file_error(file_err, root_file.as_deref(), span)
                    })?;
                }
            }
        }
    }
    // A module's protocol may use the types of the modules it depends on.
    let (imported, read) = crate::config::imported_types(&protocol.args.namespace)
        .map_err(|message| syn::Error::new(span, message))?;
    let descriptor_value = bern_syntax::lower::protocol_descriptor_with_files(&protocol, &imported)
        .map_err(|err| format_file_error(err, root_file.as_deref(), span))?;
    let read = read.iter().map(|path| path.display().to_string());
    let loaded_subfiles = protocol
        .loaded_files
        .iter()
        .map(|path| path.display().to_string());
    let track_imports = quote!(
        #(const _: &[u8] = ::core::include_bytes!(#read);)*
        #(const _: &[u8] = ::core::include_bytes!(#loaded_subfiles);)*
    );
    let descriptor_tokens = descriptor::tokens(&descriptor_value);
    let track_build = crate::config::track_build();

    let p = quote!(::bern::__private::protocol);
    let b = quote!(::bern::bind);

    // Keep the user's items (including expanded submodules), minus Bern helper attributes.
    let (_, items) = protocol.module.content.as_ref().unwrap();
    let kept = expand_protocol_items(items, 0)?;

    let value_paths: BTreeMap<String, Vec<syn::Ident>> = protocol
        .values
        .iter()
        .map(|v| (v.name.to_string(), v.module_path.clone()))
        .collect();

    let state_name = qualify_item_path(&protocol.state.module_path, &protocol.state.name, false);
    let state_fields: Vec<_> = protocol.state.fields.iter().map(|f| &f.name).collect();
    let state_types: Vec<TokenStream> = protocol
        .state
        .fields
        .iter()
        .map(|f| {
            resolve_syn_type(
                &f.syn_ty,
                &protocol.state.module_path,
                &value_paths,
                &protocol,
                false,
            )
        })
        .collect();
    let state_const_idents: Vec<_> = protocol
        .state
        .fields
        .iter()
        .map(|f| field_index_const_ident(&f.name))
        .collect();
    let state_count = state_fields.len();
    let stream_pairs: Vec<(usize, &syn::Ident, bool)> = protocol
        .state
        .fields
        .iter()
        .enumerate()
        .filter(|(_, f)| f.stream)
        .map(|(i, f)| (i, &f.name, f.per_session))
        .collect();
    let stream_positions: Vec<usize> = stream_pairs.iter().map(|(i, _, _)| *i).collect();
    let stream_fields: Vec<&syn::Ident> = stream_pairs.iter().map(|(_, name, _)| *name).collect();

    let per_session_pairs: Vec<(usize, &syn::Ident, TokenStream)> = protocol
        .state
        .fields
        .iter()
        .enumerate()
        .filter(|(_, f)| f.per_session)
        .map(|(i, f)| {
            (
                i,
                &f.name,
                resolve_syn_type(
                    &f.syn_ty,
                    &protocol.state.module_path,
                    &value_paths,
                    &protocol,
                    false,
                ),
            )
        })
        .collect();
    let has_per_session = !per_session_pairs.is_empty();
    let per_session_positions: Vec<usize> = per_session_pairs.iter().map(|(i, _, _)| *i).collect();
    let per_session_fields: Vec<&syn::Ident> =
        per_session_pairs.iter().map(|(_, name, _)| *name).collect();
    let per_session_types: Vec<&TokenStream> =
        per_session_pairs.iter().map(|(_, _, ty)| ty).collect();
    let session_state_struct = if has_per_session {
        quote! {
            /// Per-session values for every `#[per_session]` field declared on [`#state_name`].
            #[derive(Clone, Debug, PartialEq)]
            pub struct SessionState {
                #(pub #per_session_fields: #per_session_types,)*
            }

            impl SessionState {
                /// Extract the `#[per_session]` fields from a full [`#state_name`].
                pub fn from_state(state: &#state_name) -> Self {
                    Self {
                        #(#per_session_fields: state.#per_session_fields.clone(),)*
                    }
                }
            }
        }
    } else {
        TokenStream::new()
    };
    let engine_session_state_method = if has_per_session {
        quote! {
            /// Per-session state override for `#[per_session]` fields of [`#state_name`].
            /// Returning `None` falls back to [`Engine::state`].
            fn session_state(&self, _session_id: &str) -> ::std::option::Option<&SessionState> {
                ::std::option::Option::None
            }
        }
    } else {
        TokenStream::new()
    };
    let snapshot_one_for_arms: Vec<TokenStream> = protocol
        .state
        .fields
        .iter()
        .enumerate()
        .map(|(pos, field)| {
            let fname = &field.name;
            if has_per_session && field.per_session {
                quote! {
                    #pos => ::std::option::Option::Some(if traced {
                        ::bern::__private::command::trace::snapshot_field(
                            #pos,
                            || match session {
                                ::std::option::Option::Some(ss) => #b::BernValue::to_value(&ss.#fname),
                                ::std::option::Option::None => #b::BernValue::to_value(&state.#fname),
                            },
                        )
                    } else {
                        match session {
                            ::std::option::Option::Some(ss) => #b::BernValue::to_value(&ss.#fname),
                            ::std::option::Option::None => #b::BernValue::to_value(&state.#fname),
                        }
                    }),
                }
            } else {
                quote! {
                    #pos => ::std::option::Option::Some(if traced {
                        ::bern::__private::command::trace::snapshot_field(
                            #pos,
                            || #b::BernValue::to_value(&state.#fname),
                        )
                    } else {
                        #b::BernValue::to_value(&state.#fname)
                    }),
                }
            }
        })
        .collect();
    let adapter_session_helpers = if has_per_session {
        quote! {
            #[allow(unused_variables)]
            fn snapshot_one_for(
                state: &#state_name,
                session: ::std::option::Option<&SessionState>,
                index: usize,
            ) -> ::std::option::Option<#p::Value> {
                let traced = ::bern::__private::command::trace::on(
                    ::bern::__private::command::trace::ENGINE,
                );
                match index {
                    #(#snapshot_one_for_arms)*
                    _ => ::std::option::Option::None,
                }
            }
        }
    } else {
        TokenStream::new()
    };
    let adapter_session_protocol_impls = if has_per_session {
        let snapshot_for_exprs: Vec<TokenStream> = protocol
            .state
            .fields
            .iter()
            .enumerate()
            .map(|(pos, field)| {
                let fname = &field.name;
                if field.per_session {
                    quote! {
                        if traced {
                            ::bern::__private::command::trace::snapshot_field(
                                #pos,
                                || match session {
                                    ::std::option::Option::Some(ss) => #b::BernValue::to_value(&ss.#fname),
                                    ::std::option::Option::None => #b::BernValue::to_value(&state.#fname),
                                },
                            )
                        } else {
                            match session {
                                ::std::option::Option::Some(ss) => #b::BernValue::to_value(&ss.#fname),
                                ::std::option::Option::None => #b::BernValue::to_value(&state.#fname),
                            }
                        }
                    }
                } else {
                    quote! {
                        if traced {
                            ::bern::__private::command::trace::snapshot_field(
                                #pos,
                                || #b::BernValue::to_value(&state.#fname),
                            )
                        } else {
                            #b::BernValue::to_value(&state.#fname)
                        }
                    }
                }
            })
            .collect();
        let session_stream_positions: Vec<usize> = stream_pairs
            .iter()
            .filter(|(_, _, per_session)| *per_session)
            .map(|(i, _, _)| *i)
            .collect();
        quote! {
            fn snapshot_for(&self, session_id: ::std::option::Option<&str>) -> ::std::vec::Vec<#p::Value> {
                let state = Engine::state(&self.0);
                let session = session_id.and_then(|id| Engine::session_state(&self.0, id));
                let traced = ::bern::__private::command::trace::on(::bern::__private::command::trace::ENGINE);
                ::std::vec![#(#snapshot_for_exprs),*]
            }

            fn snapshot_session_fields(
                &self,
                session_id: &str,
                indices: ::std::option::Option<&[usize]>,
            ) -> ::std::vec::Vec<(usize, #p::Value)> {
                let state = Engine::state(&self.0);
                let session = Engine::session_state(&self.0, session_id);
                let mut out = ::std::vec::Vec::new();
                for &pos in &[#(#per_session_positions),*] {
                    if indices.is_none_or(|filter| filter.contains(&pos))
                        && let ::std::option::Option::Some(value) = Self::snapshot_one_for(state, session, pos)
                    {
                        out.push((pos, value));
                    }
                }
                out
            }

            fn snapshot_session_stream_fields(&self, session_id: &str) -> ::std::vec::Vec<(usize, #p::Value)> {
                let state = Engine::state(&self.0);
                let session = Engine::session_state(&self.0, session_id);
                let mut out = ::std::vec::Vec::new();
                for &pos in &[#(#session_stream_positions),*] {
                    if let ::std::option::Option::Some(value) = Self::snapshot_one_for(state, session, pos) {
                        out.push((pos, value));
                    }
                }
                out
            }
        }
    } else {
        TokenStream::new()
    };
    let woken_stream_block = quote! {
        let _state = Engine::state(&self.0);
        ::std::option::Option::Some(::std::vec![
            #((#stream_positions, #b::BernValue::to_value(&_state.#stream_fields))),*
        ])
    };

    let all_commands: Vec<(&bern_syntax::CommandsItem, &bern_syntax::CommandItem)> = protocol
        .commands
        .iter()
        .flat_map(|group| group.methods.iter().map(move |method| (group, method)))
        .collect();
    let invoke_arms = all_commands
        .iter()
        .enumerate()
        .map(|(index, (group, method))| {
            let trait_path = qualify_item_path(&group.module_path, &group.name, false);
            let name = &method.name;
            let params: Vec<_> = (0..method.params.len())
                .map(|position| format_ident!("p{}", position))
                .collect();
            let types: Vec<TokenStream> = method
                .params
                .iter()
                .map(|param| {
                    resolve_syn_type(
                        &param.syn_ty,
                        &group.module_path,
                        &value_paths,
                        &protocol,
                        false,
                    )
                })
                .collect();
            let positions: Vec<_> = (0..method.params.len()).collect();
            quote! {
                #index => {
                    #(let #params: #types = #b::BernValue::from_value(&invocation.params[#positions])?;)*
                    let result = #trait_path::#name(&mut self.0, #(#params),*)?;
                    ::std::result::Result::Ok(#b::BernValue::to_value(&result))
                }
            }
        });

    let all_queries: Vec<(&bern_syntax::QueriesItem, &bern_syntax::QueryItem)> = protocol
        .queries
        .iter()
        .flat_map(|group| group.methods.iter().map(move |method| (group, method)))
        .collect();
    let engine_trait_paths: Vec<TokenStream> = protocol
        .commands
        .iter()
        .map(|group| qualify_item_path(&group.module_path, &group.name, false))
        .chain(
            protocol
                .queries
                .iter()
                .map(|group| qualify_item_path(&group.module_path, &group.name, false)),
        )
        .collect();
    let engine_bound = quote!(#(#engine_trait_paths)+*);
    let first_query = all_commands.len();
    let query_arms = all_queries
        .iter()
        .enumerate()
        .map(|(offset, (group, method))| {
            let index = first_query + offset;
            let name = &method.name;
            let queries_path = qualify_item_path(&group.module_path, &group.name, false);
            let params: Vec<_> = (0..method.params.len())
                .map(|position| format_ident!("p{}", position))
                .collect();
            let types: Vec<TokenStream> = method
                .params
                .iter()
                .map(|param| {
                    resolve_syn_type(
                        &param.syn_ty,
                        &group.module_path,
                        &value_paths,
                        &protocol,
                        false,
                    )
                })
                .collect();
            let positions: Vec<_> = (0..method.params.len()).collect();
            quote! {
                #index => {
                    let decoded = (|| -> ::std::result::Result<_, #p::CommandError> {
                        ::std::result::Result::Ok((#(<#types as #b::BernValue>::from_value(&invocation.params[#positions])?,)*))
                    })();
                    match decoded {
                        ::std::result::Result::Ok((#(#params,)*)) => #queries_path::#name(
                            &self.0,
                            #(#params,)*
                            ::bern::query::Answer::new(answer),
                        ),
                        ::std::result::Result::Err(error) => answer.send(::std::result::Result::Err(error)),
                    }
                }
            }
        });
    let query_fn = if all_queries.is_empty() {
        TokenStream::new()
    } else {
        quote! {
            fn query(
                &self,
                invocation: &#p::Invocation,
                answer: ::bern::__private::command::QueryAnswer,
            ) {
                match invocation.command {
                    #(#query_arms)*
                    _ => answer.send(::std::result::Result::Err(#p::CommandError::new(
                        "unknown_command",
                        "unknown query index",
                    ))),
                }
            }
        }
    };
    let query_methods = all_queries.iter().map(|(group, method)| {
        let name = &method.name;
        let params: Vec<_> = method.params.iter().map(|param| &param.name).collect();
        let types: Vec<TokenStream> = method
            .params
            .iter()
            .map(|param| {
                resolve_syn_type(
                    &param.syn_ty,
                    &group.module_path,
                    &value_paths,
                    &protocol,
                    false,
                )
            })
            .collect();
        let result = resolve_syn_type(
            &method.result_ty,
            &group.module_path,
            &value_paths,
            &protocol,
            false,
        );
        // A `Query` over an optional result shows the value inside it.
        let shown = match (&method.result, option_inner(&method.result_ty)) {
            (bern_syntax::TypeRef::Optional(_), Some(inner)) => {
                resolve_syn_type(inner, &group.module_path, &value_paths, &protocol, false)
            }
            _ => result.clone(),
        };
        let doc = if method.doc.is_empty() {
            format!("Binding of the `{}` query.", method.name)
        } else {
            method.doc.clone()
        };
        quote! {
            #[doc = #doc]
            #[allow(unused_variables)]
            pub fn #name(&self, #(#params: #types),*) -> #b::QueryRef<#result, #shown> {
                #b::QueryRef::declared()
            }
        }
    });

    let client_methods = all_commands.iter().map(|(group, method)| {
        let name = &method.name;
        let params: Vec<_> = method.params.iter().map(|param| &param.name).collect();
        let types: Vec<TokenStream> = method
            .params
            .iter()
            .map(|param| {
                resolve_syn_type(
                    &param.syn_ty,
                    &group.module_path,
                    &value_paths,
                    &protocol,
                    false,
                )
            })
            .collect();
        let doc = if method.doc.is_empty() {
            format!("Reference to the `{}` command.", method.name)
        } else {
            method.doc.clone()
        };
        quote! {
            #[doc = #doc]
            #[allow(unused_variables)]
            pub fn #name(&self, #(#params: #types),*) -> #b::CommandRef {
                #b::CommandRef::declared()
            }
        }
    });

    // What other modules reach this one through: queued commands, events
    // and the current state, all through the application engine's outbox.
    let o = quote!(::bern::__private::command::outbox);
    let namespace = &protocol.args.namespace;
    let calls = all_commands.iter().enumerate().map(|(index, (group, method))| {
        let name = &method.name;
        let params: Vec<_> = method.params.iter().map(|param| &param.name).collect();
        let types: Vec<TokenStream> = method
            .params
            .iter()
            .map(|param| {
                resolve_syn_type(
                    &param.syn_ty,
                    &group.module_path,
                    &value_paths,
                    &protocol,
                    true,
                )
            })
            .collect();
        let doc = format!(
            "Queue `{namespace}.{name}` to run after the command being handled."
        );
        quote! {
            #[doc = #doc]
            pub fn #name(#(#params: #types),*) {
                #o::call(#namespace, #index, ::std::vec![#(#b::BernValue::to_value(&#params)),*]);
            }
        }
    });
    let all_events: Vec<(&bern_syntax::EventsItem, &bern_syntax::EventItem)> = protocol
        .events
        .iter()
        .flat_map(|group| group.methods.iter().map(move |event| (group, event)))
        .collect();
    let events = all_events.iter().map(|(group, event)| {
        let name = &event.name;
        let event_name = name.to_string();
        let params: Vec<_> = event.params.iter().map(|param| &param.name).collect();
        let types: Vec<TokenStream> = event
            .params
            .iter()
            .map(|param| {
                resolve_syn_type(
                    &param.syn_ty,
                    &group.module_path,
                    &value_paths,
                    &protocol,
                    true,
                )
            })
            .collect();
        let doc = if event.doc.is_empty() {
            format!("Emit `{namespace}.{name}`.")
        } else {
            event.doc.clone()
        };
        quote! {
            #[doc = #doc]
            pub fn #name(#(#params: #types),*) {
                #o::emit(#namespace, #event_name, ::std::vec![#(#b::BernValue::to_value(&#params)),*]);
            }
        }
    });
    let state_positions: Vec<_> = (0..state_fields.len()).collect();
    let reach = quote! {
        /// Commands of this module for the modules depending on it. Each
        /// queues its command to run after the command being handled.
        pub mod calls {
            #![allow(unused_imports)]
            use super::*;
            use ::bern::prelude::*;
            #(#calls)*
        }

        /// The events this module emits to the modules depending on it,
        /// which answer them after the command being handled.
        pub mod emit {
            #![allow(unused_imports)]
            use super::*;
            use ::bern::prelude::*;
            #(#events)*
        }

        /// This module's current state, for a module depending on it while
        /// it handles a command; `None` elsewhere or while this module is
        /// off.
        pub fn current_state() -> ::std::option::Option<#state_name> {
            let values = #o::state_of(#namespace)?;
            ::std::option::Option::Some(#state_name {
                #(#state_fields: #b::BernValue::from_value(values.get(#state_positions)?).ok()?,)*
            })
        }
    };
    let vis = &protocol.module.vis;
    let ident = &protocol.module.ident;
    let attrs: Vec<_> = protocol
        .module
        .attrs
        .iter()
        .filter(|attr| !is_bern_attr(attr, "protocol") && !attr.path().is_ident("path"))
        .collect();
    let track = crate::component::track(languages.as_ref());
    // The application composes a `modules` state field with a switch per
    // optional module; the shell's client carries it for `app.modules.<id>`.
    let module_manifests = optional
        .manifests
        .iter()
        .map(|path| path.display().to_string());
    let track_modules = quote!(#(const _: &[u8] = ::core::include_bytes!(#module_manifests);)*);
    let (modules_field, modules_record) = if optional.ids.is_empty() {
        (TokenStream::new(), TokenStream::new())
    } else {
        let ids = optional
            .ids
            .iter()
            .map(|id| {
                syn::parse_str::<syn::Ident>(id).map_err(|_| {
                    syn::Error::new(span, format!("module id `{id}` is not a Rust name"))
                })
            })
            .collect::<syn::Result<Vec<_>>>()?;
        let docs = optional
            .ids
            .iter()
            .map(|id| format!("Whether the `{id}` module runs."));
        (
            quote!(
                /// Which optional modules run.
                pub modules: Modules,
            ),
            quote! {
                /// The application's optional modules, one switch each.
                #[derive(Clone)]
                pub struct Modules {
                    #(#[doc = #docs] pub #ids: <bool as #b::BernValue>::Ref,)*
                }
            },
        )
    };
    Ok(quote! {
        #track_build
        #track_imports
        #(#attrs)*
        #vis mod #ident {
            #(#kept)*

            #session_state_struct

            /// Position of each state field in the protocol descriptor, for
            /// [`Engine::take_dirty_fields`].
            pub mod field_index {
                #(pub const #state_const_idents: usize = #state_positions;)*
            }

            /// Implemented by the application engine next to the command
            /// and query traits.
            pub trait Engine: #engine_bound + ::std::marker::Send + 'static {
                /// The current read-only state snapshot.
                fn state(&self) -> &#state_name;

                #engine_session_state_method

                /// Called when a UI or WebUI session attaches to the engine host.
                fn session_opened(&mut self, _session_id: &str) {}

                /// Called when a UI or WebUI session disconnects so the engine can
                /// release per-session state or background work.
                fn session_closed(&mut self, _session_id: &str) {}

                /// Sessions whose `#[per_session]` fields may have changed since the
                /// last publication, in addition to the invoking session.
                ///
                /// Returning `None` diffs all subscribed sessions (the default).
                /// Returning `Some(ids)` limits non-invoking session diffing to those ids.
                fn take_dirty_sessions(&mut self) -> ::std::option::Option<::std::vec::Vec<::std::string::String>> {
                    ::std::option::Option::None
                }

                /// The local state field indices that may have changed since the
                /// last snapshot, consuming any dirty tracking maintained by the
                /// engine.
                ///
                /// Returning `None` snapshots every field (the default).
                /// Returning `Some(indices)` snapshots only those fields
                /// (deduplicated and in bounds); an empty vector skips
                /// snapshotting and comparison entirely.
                fn take_dirty_fields(&mut self) -> ::std::option::Option<::std::vec::Vec<usize>> {
                    ::std::option::Option::None
                }

                /// For an application with optional modules: the modules it
                /// starts with, as saved from `modules_changed`. `None`
                /// keeps each module's default.
                fn initial_modules(&self) -> ::std::option::Option<::std::vec::Vec<::std::string::String>> {
                    ::std::option::Option::None
                }

                /// For an application with optional modules: the modules
                /// running after a change, for the engine to save.
                fn modules_changed(&mut self, enabled: &[::std::string::String]) {
                    let _ = enabled;
                }

                /// Take in the results of work started elsewhere, after its
                /// `bern::wake::Waker` was woken, and once as the
                /// application starts. The state is published afterwards.
                fn wake(&mut self) {}

                /// The last `wake` left the state as it was, so publishing
                /// can skip reading it. Worth saying for a large state in
                /// an application woken many times a second.
                fn quiet(&self) -> bool {
                    false
                }
            }

            /// The protocol descriptor: types, state and command catalog.
            pub fn descriptor() -> &'static #p::ProtocolDescriptor {
                static DESCRIPTOR: ::std::sync::OnceLock<#p::ProtocolDescriptor> =
                    ::std::sync::OnceLock::new();
                DESCRIPTOR.get_or_init(|| #descriptor_tokens)
            }

            /// Connects an engine to the generic command host.
            pub struct Adapter<E>(pub E);

            impl<E: Engine> Adapter<E> {
                #adapter_session_helpers

                #[allow(unused_variables)]
                fn snapshot_one(state: &#state_name, index: usize) -> ::std::option::Option<#p::Value> {
                    let traced = ::bern::__private::command::trace::on(
                        ::bern::__private::command::trace::ENGINE,
                    );
                    match index {
                        #(
                            #state_positions => ::std::option::Option::Some(if traced {
                                ::bern::__private::command::trace::snapshot_field(
                                    #state_positions,
                                    || #b::BernValue::to_value(&state.#state_fields),
                                )
                            } else {
                                #b::BernValue::to_value(&state.#state_fields)
                            }),
                        )*
                        _ => ::std::option::Option::None,
                    }
                }

                fn snapshot_dirty(
                    &self,
                    indices: ::std::vec::Vec<usize>,
                ) -> ::std::vec::Vec<(usize, #p::Value)> {
                    if indices.is_empty() {
                        return ::std::vec::Vec::new();
                    }
                    let state = Engine::state(&self.0);
                    let mut seen = [false; #state_count];
                    let mut out = ::std::vec::Vec::with_capacity(indices.len().min(#state_count));
                    for index in indices {
                        if let ::std::option::Option::Some(slot) = seen.get_mut(index)
                            && !*slot
                        {
                            *slot = true;
                            if let ::std::option::Option::Some(value) =
                                Self::snapshot_one(state, index)
                            {
                                out.push((index, value));
                            }
                        }
                    }
                    out
                }
            }

            impl<E: Engine> ::bern::__private::command::EngineProtocol for Adapter<E> {
                fn descriptor(&self) -> &'static #p::ProtocolDescriptor {
                    descriptor()
                }

                fn invoke(
                    &mut self,
                    invocation: &#p::Invocation,
                ) -> ::std::result::Result<#p::Value, #p::CommandError> {
                    match invocation.command {
                        #(#invoke_arms)*
                        _ => ::std::result::Result::Err(#p::CommandError::new(
                            "unknown_command",
                            "unknown command index",
                        )),
                    }
                }

                #query_fn

                fn snapshot(&self) -> ::std::vec::Vec<#p::Value> {
                    let state = Engine::state(&self.0);
                    // A traced engine times each field; untraced, the one
                    // check is all it costs.
                    if ::bern::__private::command::trace::on(::bern::__private::command::trace::ENGINE) {
                        ::std::vec![#(::bern::__private::command::trace::snapshot_field(
                            #state_positions,
                            || #b::BernValue::to_value(&state.#state_fields),
                        )),*]
                    } else {
                        ::std::vec![#(#b::BernValue::to_value(&state.#state_fields)),*]
                    }
                }

                fn initial_modules(&self) -> ::std::option::Option<::std::vec::Vec<::std::string::String>> {
                    Engine::initial_modules(&self.0)
                }

                fn modules_changed(&mut self, enabled: &[::std::string::String]) {
                    Engine::modules_changed(&mut self.0, enabled)
                }

                fn wake(&mut self) {
                    Engine::wake(&mut self.0)
                }

                fn invoked_fields(&mut self) -> ::std::option::Option<::std::vec::Vec<(usize, #p::Value)>> {
                    Engine::take_dirty_fields(&mut self.0)
                        .map(|indices| self.snapshot_dirty(indices))
                }

                fn woken_fields(&mut self) -> ::std::option::Option<::std::vec::Vec<(usize, #p::Value)>> {
                    if let ::std::option::Option::Some(indices) =
                        Engine::take_dirty_fields(&mut self.0)
                    {
                        return ::std::option::Option::Some(self.snapshot_dirty(indices));
                    }
                    if !Engine::quiet(&self.0) {
                        return ::std::option::Option::None;
                    }
                    #woken_stream_block
                }

                fn quiet(&self) -> bool {
                    Engine::quiet(&self.0)
                }

                #adapter_session_protocol_impls

                fn session_opened(&mut self, session_id: &str) {
                    Engine::session_opened(&mut self.0, session_id)
                }

                fn session_closed(&mut self, session_id: &str) {
                    Engine::session_closed(&mut self.0, session_id)
                }

                fn take_dirty_sessions(&mut self) -> ::std::option::Option<::std::vec::Vec<::std::string::String>> {
                    Engine::take_dirty_sessions(&mut self.0)
                }
            }

            /// Typed client used by UI declarations: read-only state bindings
            /// and command references.
            #[derive(Clone)]
            pub struct Client {
                #(pub #state_fields: <#state_types as #b::BernValue>::Ref,)*
                #modules_field
            }

            #modules_record

            impl Client {
                #(#client_methods)*
                #(#query_methods)*
            }

            impl #b::Prop for Client {
                type Ref = Client;
            }

            impl #b::ToRef for Client {
                type Ref = Client;
                fn to_ref(&self) -> Client {
                    self.clone()
                }
            }

            #reach

            #track
            #track_modules
        }
    })
}

/// Upper-case constant name for a state field identifier (`r#type` -> `TYPE`).
fn field_index_const_ident(ident: &syn::Ident) -> syn::Ident {
    let raw = ident.to_string();
    let stripped = raw.strip_prefix("r#").unwrap_or(&raw);
    syn::Ident::new(&stripped.to_ascii_uppercase(), ident.span())
}

/// `T` when `ty` is written `Option<T>`.
fn option_inner(ty: &syn::Type) -> Option<&syn::Type> {
    let syn::Type::Path(path) = ty else {
        return None;
    };
    let last = path.path.segments.last()?;
    if last.ident != "Option" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    match args.args.first() {
        Some(syn::GenericArgument::Type(inner)) => Some(inner),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand_sample(body: TokenStream) -> syn::ItemMod {
        let tokens = expand(quote!(namespace = "demo", version = 1), body).expect("expand");
        let file: syn::File = syn::parse2(tokens).expect("expanded output must be valid Rust");
        file.items
            .into_iter()
            .find_map(|item| match item {
                Item::Mod(m) => Some(m),
                _ => None,
            })
            .expect("expanded protocol module")
    }

    #[test]
    fn generates_field_index_constants_and_dirty_field_hooks() {
        let module = expand_sample(quote! {
            pub mod demo {
                #[state]
                pub struct State {
                    pub counter: i64,
                    pub big_list: Vec<String>,
                    #[stream]
                    pub stream_pos: i64,
                    pub r#type: String,
                }

                #[commands]
                pub trait Commands {
                    fn bump(&mut self, delta: i64) -> Result<(), CommandError>;
                }
            }
        });
        let (_, items) = module.content.as_ref().expect("inline mod");

        // 1. `pub mod field_index` exports upper-case constants in descriptor order.
        let field_index_mod = items
            .iter()
            .find_map(|item| match item {
                Item::Mod(m) if m.ident == "field_index" => Some(m),
                _ => None,
            })
            .expect("field_index module");
        let consts: Vec<(String, String)> = field_index_mod
            .content
            .as_ref()
            .unwrap()
            .1
            .iter()
            .filter_map(|item| match item {
                Item::Const(c) => Some((c.ident.to_string(), quote!(#c).to_string())),
                _ => None,
            })
            .collect();
        let names: Vec<&str> = consts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["COUNTER", "BIG_LIST", "STREAM_POS", "TYPE"]);
        assert!(consts[0].1.contains("= 0usize") || consts[0].1.contains("= 0"));
        assert!(consts[3].1.contains("= 3usize") || consts[3].1.contains("= 3"));

        // 2. `Engine` trait declares defaulted `take_dirty_fields`.
        let engine_trait = items
            .iter()
            .find_map(|item| match item {
                Item::Trait(t) if t.ident == "Engine" => Some(t),
                _ => None,
            })
            .expect("Engine trait");
        let take_dirty = engine_trait.items.iter().find_map(|item| match item {
            syn::TraitItem::Fn(f) if f.sig.ident == "take_dirty_fields" => Some(f),
            _ => None,
        });
        let take_dirty = take_dirty.expect("take_dirty_fields method on Engine");
        assert!(
            take_dirty.default.is_some(),
            "take_dirty_fields must have a default None implementation for backward compatibility"
        );

        // 3. `Adapter` implements both `invoked_fields` and `woken_fields` via `take_dirty_fields`.
        let rendered = quote!(#module).to_string();
        assert!(rendered.contains("fn invoked_fields"));
        assert!(rendered.contains("fn woken_fields"));
        assert!(rendered.contains("fn snapshot_one"));
        assert!(rendered.contains("fn snapshot_dirty"));
        assert!(rendered.contains("Engine :: take_dirty_fields"));
        assert!(rendered.contains("let mut seen = [false ; 4usize]"));
    }

    #[test]
    fn empty_state_expands_cleanly_with_zero_length_seen_array() {
        let module = expand_sample(quote! {
            pub mod empty_demo {
                #[state]
                pub struct State {}

                #[commands]
                pub trait Commands {
                    fn ping(&mut self) -> Result<(), CommandError>;
                }
            }
        });
        let rendered = quote!(#module).to_string();
        assert!(rendered.contains("pub mod field_index { }"));
        assert!(rendered.contains("let mut seen = [false ; 0usize]"));
    }

    #[test]
    fn generates_session_state_struct_and_hooks_for_per_session_fields() {
        let module = expand_sample(quote! {
            pub mod demo {
                #[state]
                pub struct State {
                    pub library_count: i64,
                    #[per_session]
                    pub playing: bool,
                    #[per_session]
                    #[stream]
                    pub position_ms: i64,
                }

                #[commands]
                pub trait Commands {
                    fn toggle(&mut self) -> Result<(), CommandError>;
                }
            }
        });
        let rendered = quote!(#module).to_string();
        assert!(rendered.contains("pub struct SessionState"));
        assert!(rendered.contains("pub fn from_state"));
        assert!(rendered.contains("fn session_state"));
        assert!(rendered.contains("fn session_opened"));
        assert!(rendered.contains("fn session_closed"));
        assert!(rendered.contains("fn take_dirty_sessions"));
        assert!(rendered.contains("fn snapshot_for"));
        assert!(rendered.contains("fn snapshot_session_fields"));
        assert!(rendered.contains("fn snapshot_session_stream_fields"));
    }

    #[test]
    fn expands_submodules_and_multiple_command_query_event_traits() {
        let module = expand_sample(quote! {
            pub mod workspace {
                use bern::prelude::*;

                mod types {
                    mod deep {
                        #[value]
                        pub struct Brush {
                            pub size: f64,
                        }
                    }
                    pub use deep::*;
                }
                pub use types::*;

                mod state {
                    use super::Brush;

                    #[state]
                    pub struct State {
                        pub brush: Brush,
                        pub layers: i64,
                    }
                }
                pub use state::*;

                pub mod canvas {
                    use bern::prelude::*;
                    use super::Brush;

                    #[commands]
                    pub trait CanvasCommands {
                        fn set_brush(&mut self, brush: Brush) -> Result<(), CommandError>;
                    }

                    #[queries]
                    pub trait CanvasQueries {
                        #[reads(brush)]
                        fn active_brush(&self, answer: Answer<Brush>);
                    }

                    #[events]
                    pub trait CanvasEvents {
                        fn brush_updated(&self, brush: Brush);
                    }
                }

                pub mod layers {
                    use bern::prelude::*;

                    #[commands]
                    pub trait LayerCommands {
                        fn add_layer(&mut self, name: String) -> Result<i64, CommandError>;
                    }

                    #[queries]
                    pub trait LayerQueries {
                        #[reads(layers)]
                        fn layer_count(&self, answer: Answer<i64>);
                    }

                    #[events]
                    pub trait LayerEvents {
                        fn layer_added(&self, id: i64);
                    }
                }
            }
        });
        let rendered = quote!(#module).to_string();
        // Nested private module at depth 2 is widened to `pub(super)` for protocol root access.
        assert!(rendered.contains("pub (super) mod deep"), "{rendered}");
        // Engine requires every command and query trait by qualified submodule path.
        assert!(
            rendered.contains(
                "pub trait Engine : self :: canvas :: CanvasCommands + self :: layers :: LayerCommands + self :: canvas :: CanvasQueries + self :: layers :: LayerQueries"
            ),
            "{rendered}"
        );
        // Adapter dispatches commands 0 and 1 to their owning traits, and queries 2 and 3.
        assert!(
            rendered.contains("self :: canvas :: CanvasCommands :: set_brush"),
            "{rendered}"
        );
        assert!(
            rendered.contains("self :: layers :: LayerCommands :: add_layer"),
            "{rendered}"
        );
        assert!(
            rendered.contains("self :: canvas :: CanvasQueries :: active_brush"),
            "{rendered}"
        );
        assert!(
            rendered.contains("self :: layers :: LayerQueries :: layer_count"),
            "{rendered}"
        );
        // Events traits are erased, and both event emitters appear in `emit`.
        assert!(!rendered.contains("trait CanvasEvents"), "{rendered}");
        assert!(!rendered.contains("trait LayerEvents"), "{rendered}");
        assert!(rendered.contains("pub fn brush_updated"), "{rendered}");
        assert!(rendered.contains("pub fn layer_added"), "{rendered}");
        // Value type from nested submodule is qualified in Client and calls/emit.
        assert!(
            rendered.contains("self :: types :: deep :: Brush"),
            "{rendered}"
        );
        assert!(
            rendered.contains("super :: types :: deep :: Brush"),
            "{rendered}"
        );
    }
}
