//! Markdown shared by the external CLI skill and the in-process assistant.
//! Callers choose visible entries and the invocation syntax for their transport.

use crate::{CommandSpec, Retry, StateField, Type, TypeTable};
use std::fmt::Write as _;

/// One line of text: a doc comment's lines joined with spaces.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One line of text inside a Markdown table cell.
pub fn cell(text: &str) -> String {
    one_line(text).replace('|', "\\|")
}

/// The type of a parameter or field as the command line takes it: the
/// variants of an enum without data, else the catalog's spelling.
fn type_text(ty: &Type, types: &TypeTable) -> String {
    match ty {
        Type::Enum { name } => match types.enum_def(name) {
            Some(def) if def.is_unit_only() => def
                .variants
                .iter()
                .map(|variant| variant.name.as_str())
                .collect::<Vec<_>>()
                .join("|"),
            _ => ty.display(),
        },
        Type::Optional { inner } => type_text(inner, types),
        other => other.display(),
    }
}

/// Named types the listed entries use, each with the table defining it,
/// in order of first use.
#[derive(Default)]
pub struct Types<'a> {
    pub seen: Vec<(String, &'a TypeTable)>,
}

impl<'a> Types<'a> {
    pub fn add(&mut self, ty: &Type, types: &'a TypeTable) {
        match ty {
            Type::Optional { inner } | Type::List { inner } => self.add(inner, types),
            Type::Enum { name } | Type::Record { name } => {
                if self.seen.iter().any(|(seen, _)| seen == name) {
                    return;
                }
                self.seen.push((name.clone(), types));
                if let Some(def) = types.record_def(name) {
                    for field in &def.fields {
                        self.add(&field.ty, types);
                    }
                }
                if let Some(def) = types.enum_def(name) {
                    for variant in &def.variants {
                        for field in &variant.fields {
                            self.add(&field.ty, types);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub fn add_spec(&mut self, spec: &CommandSpec, types: &'a TypeTable) {
        for param in &spec.params {
            self.add(&param.ty, types);
        }
        self.add(&spec.result, types);
    }
}

pub fn codes(errors: &[String]) -> String {
    errors
        .iter()
        .map(|code| format!("`{code}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn command(
    out: &mut String,
    cli: Option<&str>,
    spec: &CommandSpec,
    types: &TypeTable,
    common: &[String],
) {
    let path = spec.external.cli.join(" ");
    if let Some(cli) = cli {
        let _ = writeln!(out, "### `{cli} {path}`\n");
    } else {
        let _ = writeln!(out, "### `{}` (CLI `{path}`)\n", spec.id);
    }
    let doc = spec.doc.trim();
    if !doc.is_empty() {
        let doc: Vec<&str> = doc.lines().map(str::trim).collect();
        let _ = writeln!(out, "{}\n", doc.join("\n"));
    }
    for param in &spec.params {
        let optional = matches!(param.ty, Type::Optional { .. });
        let _ = write!(
            out,
            "- `--{} <{}>`",
            param.name.replace('_', "-"),
            type_text(&param.ty, types)
        );
        if cli.is_none() {
            let requirement = if optional {
                "optional, may be null"
            } else {
                "required"
            };
            let _ = write!(out, " (JSON `{}`, {requirement})", param.name);
        } else if optional {
            out.push_str(" (optional; `none` for no value)");
        }
        let doc = one_line(&param.doc);
        if !doc.is_empty() {
            let _ = write!(out, ": {doc}");
        }
        out.push('\n');
    }
    if !spec.params.is_empty() {
        out.push('\n');
    }
    let mut facts = Vec::new();
    if spec.result != Type::Unit {
        facts.push(format!("Result: `{}`.", spec.result.display()));
    } else if cli.is_none() {
        facts.push("Result: `null`.".into());
    }
    let errors: Vec<String> = spec
        .errors
        .iter()
        .filter(|code| !common.contains(code))
        .cloned()
        .collect();
    if !errors.is_empty() {
        let also = if common.is_empty() { "" } else { "also " };
        facts.push(format!("Errors: {also}{}.", codes(&errors)));
    }
    if let Some(event) = &spec.on {
        facts.push(format!("Also runs by itself after the event `{event}`."));
    }
    if spec.policy.retry == Retry::Idempotent && !spec.is_query() {
        facts.push("Repeating it leaves the same state.".into());
    }
    if !facts.is_empty() {
        let _ = writeln!(out, "{}\n", facts.join(" "));
    }
}

pub fn type_section(out: &mut String, name: &str, types: &TypeTable) {
    if let Some(def) = types.record_def(name) {
        let _ = writeln!(
            out,
            "### `{name}`\n\nA JSON object with every one of these fields:\n\n| Field | Type | Meaning |\n| --- | --- | --- |"
        );
        for field in &def.fields {
            let _ = writeln!(
                out,
                "| `{}` | `{}` | {} |",
                field.name,
                field.ty.display(),
                cell(&field.doc)
            );
        }
        out.push('\n');
    } else if let Some(def) = types.enum_def(name) {
        if def.is_unit_only() {
            let variants: Vec<String> = def
                .variants
                .iter()
                .map(|variant| format!("`\"{}\"`", variant.name))
                .collect();
            let _ = writeln!(out, "### `{name}`\n\nOne of {}.\n", variants.join(", "));
        } else {
            let _ = writeln!(
                out,
                "### `{name}`\n\nA variant name as a JSON string, or for a variant with fields an object `{{\"Variant\": {{fields}}}}`:\n"
            );
            for variant in &def.variants {
                if variant.fields.is_empty() {
                    let _ = writeln!(out, "- `\"{}\"`", variant.name);
                } else {
                    let fields: Vec<String> = variant
                        .fields
                        .iter()
                        .map(|field| format!("`{}`: `{}`", field.name, field.ty.display()))
                        .collect();
                    let _ = writeln!(out, "- `{}` with {}", variant.name, fields.join(", "));
                }
            }
            out.push('\n');
        }
    }
}

pub fn state_field(out: &mut String, field: &StateField) {
    let _ = writeln!(
        out,
        "| `{}` | `{}` | {} |",
        field.name,
        field.ty.display(),
        cell(&field.doc)
    );
}
