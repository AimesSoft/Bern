//! Per-run view of the live command schema. Store references to visible specs,
//! never a serialized manual. Documentation tools confer no execution rights.
use super::*;
use bern_protocol::{CommandSpec, StateField, Type, TypeTable, skill::Types};
use std::fmt::Write as _;
mod markdown;
use markdown::Page;

pub(super) const TOOLS: [&str; 4] = [
    "list_skills",
    "read_skill",
    "search_commands",
    "describe_command",
];

pub(super) fn schemas() -> [Value; 4] {
    let cursor = json!({"type":"integer","minimum":0,"description":"Pass the previous next_cursor to continue, with unchanged filters."});
    let text = json!({"type":"string"});
    [
        schema(
            TOOLS[0],
            "List available skill IDs, sources and summaries.",
            json!({"cursor":cursor}),
            &[],
        ),
        schema(
            TOOLS[1],
            "Read a skill by its listed ID (builtin:<chapter>, developer:<name>, or a learned skill ID with or without the learned: prefix). Built-in chapters and developer guides return Markdown.",
            json!({"id":text,"cursor":cursor}),
            &["id"],
        ),
        schema(
            TOOLS[2],
            "Find app commands by keyword in the ID, CLI path, documentation or parameters. Omit filters to browse.",
            json!({"query":text,"namespace":text,"category":{"type":"string","enum":["commands","queries","media","ui","window","trace","logs","meta"]},"cursor":cursor}),
            &[],
        ),
        schema(
            TOOLS[3],
            "Read an authorized command's signature, parameter types, result, errors and example by target ID or CLI path.",
            json!({"target":text,"cursor":cursor}),
            &["target"],
        ),
    ]
}

#[derive(Clone, Copy)]
struct Entry {
    spec: &'static CommandSpec,
    types: &'static TypeTable,
    category: &'static str,
}
impl Entry {
    fn namespace(self) -> &'static str {
        self.spec.id.split_once('.').map_or("", |p| p.0)
    }
    fn matches(self, query: &str) -> bool {
        query.is_empty()
            || self.spec.id.contains(query)
            || self.spec.external.cli.join(" ").contains(query)
            || self.spec.doc.to_lowercase().contains(query)
            || self
                .spec
                .params
                .iter()
                .any(|p| p.name.contains(query) || p.doc.to_lowercase().contains(query))
    }
}

const META: [(&str, CliTargetKind, &str); 4] = [
    (
        "state",
        CliTargetKind::State,
        "Read permitted state fields and revision. Supports optional path/fields filters.",
    ),
    (
        "sessions",
        CliTargetKind::Sessions,
        "List active UI sessions and windows.",
    ),
    (
        "help",
        CliTargetKind::Help,
        "Read CLI help. Use search_commands for paged results.",
    ),
    (
        "catalog",
        CliTargetKind::Catalog,
        "Read raw command metadata. Use describe_command for full details.",
    ),
];

const CHAPTERS: [(&str, &str); 12] = [
    (
        "application",
        "Application, command syntax and metadata operations",
    ),
    ("commands", "Application actions that can change state"),
    ("queries", "Read-only application queries"),
    ("state", "State fields and their meanings"),
    ("ui", "Inspect and operate mounted controls"),
    ("window", "Open, manage and capture windows"),
    ("media", "Players, sources and playback"),
    ("trace", "Performance tracing"),
    ("logs", "Runtime application logs"),
    (
        "types",
        "JSON record and enum definitions for available interfaces",
    ),
    ("javascript", "Combine operations in the JavaScript sandbox"),
    (
        "plugins",
        "Install, run and manage reusable JavaScript modules",
    ),
];

#[derive(Default)]
pub(super) struct Discovery {
    entries: Vec<Entry>,
    meta: Vec<(&'static str, &'static str)>,
    state: Vec<&'static StateField>,
    catalog: Option<AgentCatalog>,
    legacy: Option<String>,
    developer: &'static [(&'static str, &'static str)],
}

fn invalid(message: &str) -> Error {
    Error::new("invalid_arguments", message)
}
fn canonical_key(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut sep = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            if sep && !out.is_empty() {
                out.push('.');
            }
            out.push(ch.to_ascii_lowercase());
            sep = false;
        } else if matches!(ch, '.' | '_' | '-' | ' ' | '\t' | '/') {
            sep = true;
        }
    }
    out
}
fn string<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    match args.get(key) {
        None => Ok(""),
        Some(Value::String(s)) if s.len() <= 1024 => Ok(s),
        _ => Err(invalid(key)),
    }
}

fn summary(doc: &str) -> &str {
    let doc = doc.trim_start_matches('\u{feff}').trim_start();
    let mut lines = doc.lines();
    let mut text = lines.next().unwrap_or_default();
    if text.trim() == "---" {
        for line in lines.by_ref() {
            if line.trim() == "---" {
                break;
            }
            if let Some(description) = line.strip_prefix("description:") {
                let description = description.trim().trim_matches(['\'', '"']);
                if !description.is_empty() {
                    return &description[..description.floor_char_boundary(240)];
                }
            }
        }
        text = lines.find(|s| !s.trim().is_empty()).unwrap_or_default();
    }
    let text = text.trim_start_matches('#').trim();
    &text[..text.floor_char_boundary(240)]
}

/// Limit both the number of entries and their actual encoded size. The cursor
/// indexes matching rows, so changing the filter starts a new traversal.
fn rows(
    key: &str,
    items: impl Iterator<Item = Value>,
    start: usize,
    budget: usize,
) -> Result<Value> {
    let mut items = items.peekable();
    for _ in 0..start {
        items.next().ok_or_else(|| invalid("cursor"))?;
    }
    let mut result = Vec::new();
    let mut size = 0;
    while result.len() < 48 {
        let Some(row) = items.peek() else { break };
        let bytes = row.to_string().len() + 1;
        if size + bytes > budget {
            break;
        }
        size += bytes;
        result.push(items.next().unwrap());
    }
    if result.is_empty() && items.peek().is_some() {
        return Err(invalid("Entry exceeds the page budget"));
    }
    let next = items.peek().map(|_| start + result.len());
    Ok(json!({(key):result,"next_cursor":next}))
}

impl Discovery {
    pub(super) async fn open(tool: &ToolContext) -> Result<Self> {
        let agent = &tool.agent;
        let Some(catalog) = agent.cli.catalog()? else {
            return match tool
                .command(CliInput::Line {
                    line: "help".into(),
                })
                .await
            {
                Ok(v) => Ok(Self {
                    legacy: Some(match v {
                        Value::String(s) => s,
                        other => other.to_string(),
                    }),
                    developer: agent.application.developer,
                    ..Self::default()
                }),
                Err(e) if e.code == "permission_denied" => Ok(Self::default()),
                Err(e) => Err(e),
            };
        };
        let policy = &agent.policy;
        if !policy.allows_agent_manual() {
            return Ok(Self::default());
        }
        if let Err(e) = tool
            .authorize(Action::Command {
                target: "help".into(),
                params: json!({}),
                session: None,
                read_only: true,
            })
            .await
        {
            if e.code == "permission_denied" {
                return Ok(Self::default());
            }
            return Err(e);
        }
        let mut view = Self {
            catalog: Some(catalog),
            developer: agent.application.developer,
            ..Self::default()
        };
        for (id, kind, doc) in META {
            if policy.allows_target(id, kind) {
                view.meta.push((id, doc));
            }
        }
        if view.has_meta("state") {
            view.state.extend(
                catalog
                    .protocol
                    .state
                    .iter()
                    .filter(|field| policy.allows_state_field(&field.name)),
            );
        }
        for spec in &catalog.protocol.commands {
            let (kind, category) = if spec.is_query() {
                (CliTargetKind::EngineQuery, "queries")
            } else {
                (CliTargetKind::EngineCommand, "commands")
            };
            if policy.allows_target(&spec.id, kind) {
                view.entries.push(Entry {
                    spec,
                    types: &catalog.protocol.types,
                    category,
                });
            }
        }
        if !agent.application.players.is_empty() || agent.application.name.is_empty() {
            for spec in catalog.media.1 {
                if policy.allows_target(&spec.id, CliTargetKind::MediaCommand) {
                    view.entries.push(Entry {
                        spec,
                        types: catalog.media.0,
                        category: "media",
                    });
                }
            }
        }
        for spec in catalog.sessions.1 {
            if policy.allows_target(&spec.id, CliTargetKind::SessionCommand) {
                let category = spec.id.split_once('.').map_or("ui", |p| p.0);
                view.entries.push(Entry {
                    spec,
                    types: catalog.sessions.0,
                    category,
                });
            }
        }
        Ok(view)
    }
    fn metadata(&self, child: bool) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
        self.meta
            .iter()
            .copied()
            .filter(move |(name, _)| !child || !matches!(*name, "help" | "catalog"))
    }

    fn has_meta(&self, id: &str) -> bool {
        self.meta.iter().any(|m| m.0 == id)
    }
    fn entries(&self, child: bool) -> impl Iterator<Item = Entry> + '_ {
        self.entries
            .iter()
            .copied()
            .filter(move |e| !child || e.category == "queries")
    }
    fn find_meta(&self, child: bool, target: &str) -> Option<(&'static str, &'static str)> {
        if target.is_empty() {
            return None;
        }
        self.metadata(child).find(|m| m.0 == target).or_else(|| {
            self.metadata(child)
                .find(|m| m.0.eq_ignore_ascii_case(target))
        })
    }
    fn find_entry(&self, child: bool, target: &str) -> Option<Entry> {
        if target.is_empty() {
            return None;
        }
        if let Some(exact) = self
            .entries(child)
            .find(|e| e.spec.id == target || e.spec.external.cli.join(" ") == target)
        {
            return Some(exact);
        }
        let key = canonical_key(target);
        if key.is_empty() {
            return None;
        }
        let mut canonical = self.entries(child).filter(|e| {
            canonical_key(&e.spec.id) == key || canonical_key(&e.spec.external.cli.join(" ")) == key
        });
        if let Some(first) = canonical.next()
            && canonical.next().is_none()
        {
            return Some(first);
        }
        if !target.contains(['.', ' ', '\t', '/']) {
            let mut bare = self
                .entries(child)
                .filter(|e| canonical_key(&e.spec.name) == key);
            if let Some(first) = bare.next()
                && bare.next().is_none()
            {
                return Some(first);
            }
        }
        None
    }
    fn suggest_targets(&self, child: bool, target: &str) -> Vec<&'static str> {
        let tokens: Vec<String> = target
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|t| t.len() >= 2)
            .map(str::to_ascii_lowercase)
            .collect();
        if tokens.is_empty() {
            return Vec::new();
        }
        let mut scored: Vec<(usize, &'static str)> = self
            .entries(child)
            .map(|e| {
                let id_lower = e.spec.id.to_ascii_lowercase();
                let cli_lower = e.spec.external.cli.join(" ").to_ascii_lowercase();
                let mut score = 0usize;
                for token in &tokens {
                    if id_lower.contains(token.as_str()) || cli_lower.contains(token.as_str()) {
                        score += if e.namespace().eq_ignore_ascii_case(token) {
                            1
                        } else {
                            3
                        };
                    }
                }
                (score, e.spec.id.as_str())
            })
            .chain(self.metadata(child).map(|(id, _)| {
                let score = tokens.iter().filter(|t| id.contains(t.as_str())).count() * 3;
                (score, id)
            }))
            .filter(|(score, _)| *score > 0)
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        scored.into_iter().take(5).map(|(_, id)| id).collect()
    }
    fn types(&self, child: bool) -> Types<'static> {
        let mut types = Types::default();
        if let Some(catalog) = self.catalog {
            for field in &self.state {
                types.add(&field.ty, &catalog.protocol.types);
            }
        }
        for e in self.entries(child) {
            types.add_spec(e.spec, e.types);
        }
        types
    }
    fn has_types(&self, child: bool) -> bool {
        fn named(ty: &Type) -> bool {
            match ty {
                Type::Optional { inner } | Type::List { inner } => named(inner),
                Type::Enum { .. } | Type::Record { .. } => true,
                _ => false,
            }
        }
        self.state.iter().any(|f| named(&f.ty))
            || self
                .entries(child)
                .any(|e| named(&e.spec.result) || e.spec.params.iter().any(|p| named(&p.ty)))
    }

    fn available(&self, agent: &Agent, child: bool, id: &str) -> bool {
        match id {
            "application" => self.catalog.is_some() || (!child && self.legacy.is_some()),
            "state" => self.has_meta("state"),
            "types" => self.has_types(child),
            "javascript" | "plugins" => {
                #[cfg(feature = "javascript")]
                {
                    !child && agent.plugins.is_some()
                }
                #[cfg(not(feature = "javascript"))]
                {
                    let _ = agent;
                    false
                }
            }
            _ => self.entries(child).any(|e| e.category == id),
        }
    }

    fn builtin_rows<'a>(
        &'a self,
        agent: &'a Agent,
        child: bool,
    ) -> impl Iterator<Item = Value> + 'a {
        CHAPTERS
            .into_iter()
            .filter(move |(id, _)| self.available(agent, child, id))
            .map(move |(id, description)| {
                let count = self.entries(child).filter(|e| e.category == id).count();
                let mut item = json!({
                    "id": format!("builtin:{id}"), "source":"builtin", "description": description
                });
                if count > 0 {
                    item["commands"] = json!(count);
                }
                item
            })
    }

    fn developer_rows(&self, child: bool) -> impl Iterator<Item = Value> + '_ {
        self.developer.iter().filter(move |_| !child).map(|(id, text)| {
            json!({
                "id":format!("developer:{id}"), "source":"developer", "description":summary(text)
            })
        })
    }

    fn learned_entries(&self, agent: &Agent, child: bool) -> Result<Vec<Value>> {
        let saved = if !child && let Some(skills) = &agent.skills {
            skills.list()?
        } else {
            BTreeMap::new()
        };
        Ok(saved
            .into_values()
            .map(|skill| json!({"id":skill.id,"source":"learned","description":skill.when_to_use}))
            .collect())
    }

    fn list(&self, agent: &Agent, child: bool, cursor: usize, budget: usize) -> Result<Value> {
        let builtins = self.builtin_rows(agent, child);
        let developer = self.developer_rows(child);
        let learned = self.learned_entries(agent, child)?.into_iter();
        rows(
            "skills",
            builtins.chain(developer).chain(learned),
            cursor,
            budget,
        )
    }

    pub(super) fn prompt(
        &self,
        agent: &Agent,
        child: bool,
        out: &mut String,
    ) -> Result<(Vec<Value>, bool)> {
        if let Some(catalog) = self.catalog {
            let app = &agent.application;
            let _ = write!(
                out,
                "\nApplication: {} {} ({}).",
                app.name, app.version, catalog.protocol.namespace
            );
            let mut ids = String::new();
            for e in self.entries(child) {
                if ids.len() + e.spec.id.len() < 1024 {
                    ids.push_str(&e.spec.id);
                    ids.push(' ');
                } else {
                    ids.clear();
                    break;
                }
            }
            if !ids.is_empty() {
                let _ = write!(out, "\nVisible commands: {ids}");
            } else {
                let names = self
                    .entries(child)
                    .map(Entry::namespace)
                    .collect::<std::collections::BTreeSet<_>>();
                let _ = write!(
                    out,
                    "\nCommand namespaces (first 32): {:?}",
                    names.iter().take(32).collect::<Vec<_>>()
                );
            }
        }
        if !child && let Some(help) = &self.legacy {
            let _ = write!(
                out,
                "\nCommand help (continue via builtin:application): {}",
                &help[..help.floor_char_boundary(2048)]
            );
        }
        if self.available(agent, child, "javascript") {
            out.push_str("\nFor multi-command automation use exec_js with await bern.cli(line) or await bern.cli(target, params) (no setTimeout/fetch/filesystem), and return JSON.");
        }
        // Keep built-in/developer chapters and model-authored learned memories
        // on separate budgets so large manuals never crowd out saved procedures,
        // and learned entries never enter the system instruction.
        let list = rows(
            "skills",
            self.builtin_rows(agent, child)
                .chain(self.developer_rows(child)),
            0,
            4096,
        )?;
        let _ = write!(out, "\nSkill index (continue with list_skills): {list}");
        let learned = rows(
            "skills",
            self.learned_entries(agent, child)?.into_iter(),
            0,
            4096,
        )?;
        let more_saved = !learned["next_cursor"].is_null();
        let saved = learned["skills"].as_array().cloned().unwrap_or_default();
        Ok((saved, more_saved))
    }

    pub(super) fn tool(
        &self,
        agent: &Agent,
        child: bool,
        name: &str,
        args: &Value,
    ) -> Result<Value> {
        if !args.is_object() {
            return Err(invalid("Expected an object"));
        }
        let cursor = match args.get("cursor") {
            None | Some(Value::Null) => 0,
            Some(value) => value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| invalid("cursor"))?,
        };
        // A single discovery page should survive history compaction at the
        // smallest configured budget, including its request and JSON wrapper.
        let budget = (agent.history_bytes / 3).min(12_000);
        match name {
            "list_skills" => self.list(agent, child, cursor, budget),
            "search_commands" => {
                let query = string(args, "query")?.trim().to_lowercase();
                let namespace = string(args, "namespace")?;
                let category = string(args, "category")?;
                let commands = self
                    .entries(child)
                    .filter(|e| namespace.is_empty() || e.namespace() == namespace)
                    .filter(|e| category.is_empty() || e.category == category)
                    .filter(|e| e.matches(&query))
                    .map(|e| {
                        json!({
                            "target": e.spec.id, "cli": e.spec.external.cli.join(" "),
                            "category": e.category, "description":summary(&e.spec.doc)
                        })
                    });
                let meta = self
                    .metadata(child)
                    .filter(|(id, doc)| {
                        namespace.is_empty()
                            && (category.is_empty() || category == "meta")
                            && (id.contains(&query) || doc.to_lowercase().contains(&query))
                    })
                    .map(|(id, doc)| {
                        json!({
                            "target":id,"cli":id,"category":"meta","description":doc
                        })
                    });
                rows("commands", commands.chain(meta), cursor, budget)
            }
            "describe_command" => {
                let raw = string(args, "target")?;
                let target = raw.trim().trim_matches('`').trim();
                let mut page = Page::new(cursor, budget);
                if let Some((meta_id, doc)) = self.find_meta(child, target) {
                    if meta_id == "state" {
                        page.push(&format!(
                            "### `state`\n{doc}\nexec_cli({{\"command\":\"state\"}})\nexec_cli({{\"command\":{{\"target\":\"state\",\"params\":{{\"path\":\"<module_or_field>\"}}}}}})\nexec_cli({{\"command\":{{\"target\":\"state\",\"params\":{{\"fields\":[\"<field1>\",\"<field2>\"]}}}}}})\nOptional params: `path` (or `prefix`/`module`/`field`) matches a module prefix, state field, or dotted sub-path; `fields` selects multiple paths. Prefer filtering on large states to avoid output truncation."
                        ));
                    } else {
                        page.push(&format!(
                            "### `{meta_id}`\n{doc}\nexec_cli({{\"command\":\"{meta_id}\"}})"
                        ));
                    }
                    return page.finish(meta_id);
                }
                let entry = self.find_entry(child, target).ok_or_else(|| {
                    let suggestions = self.suggest_targets(child, target);
                    let message = if suggestions.is_empty() {
                        "Unknown or unavailable command".to_owned()
                    } else {
                        format!(
                            "Unknown or unavailable command. Available matches: {}",
                            suggestions.join(", ")
                        )
                    };
                    Error::new("unknown_command", message)
                })?;
                self.describe(agent, child, entry, &mut page);
                page.finish(&entry.spec.id)
            }
            "read_skill" => {
                let raw = string(args, "id")?;
                let id = raw.trim().trim_matches('`').trim();
                let mut page = Page::new(cursor, budget);
                if let Some(chapter) = id.strip_prefix("builtin:")
                    && self.available(agent, child, chapter)
                {
                    self.chapter(agent, child, chapter, &mut page);
                } else if !child
                    && let Some(key) = id.strip_prefix("developer:")
                    && let Some((_, doc)) = self.developer.iter().find(|(name, _)| *name == key)
                {
                    page.push(doc);
                } else if !child
                    && let Some(skills) = &agent.skills
                    && let Some(skill) = skills
                        .list()?
                        .get(id.strip_prefix("learned:").unwrap_or(id))
                {
                    return Page::learned(skill, cursor, budget);
                } else {
                    return Err(Error::new(
                        "unknown_skill",
                        "Unknown skill ID. Call list_skills to see available IDs.",
                    ));
                }
                page.finish(id)
            }
            _ => Err(Error::new("unknown_tool", name)),
        }
    }
}
