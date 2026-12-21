use super::*;
use bern_protocol::{Type, skill};

// Count the escaped JSON content, not just UTF-8 bytes. Even a page full of
// control characters must fit through the ordinary 16 KiB tool-result limit.
pub(super) struct Page {
    start: usize,
    skip: usize,
    remaining: usize,
    text: String,
    more: bool,
    invalid: bool,
}
impl Page {
    pub(super) fn new(cursor: usize, budget: usize) -> Self {
        Self {
            start: cursor,
            skip: cursor,
            remaining: budget,
            text: String::new(),
            more: false,
            invalid: false,
        }
    }
    pub(super) fn push(&mut self, s: &str) -> bool {
        if self.more || self.invalid {
            return false;
        }
        if self.skip >= s.len() {
            self.skip -= s.len();
            return true;
        }
        let Some(s) = s.get(self.skip..) else {
            self.invalid = true;
            return false;
        };
        self.skip = 0;
        for ch in s.chars() {
            let bytes = match ch {
                '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
                '\0'..='\u{1f}' => 6,
                _ => ch.len_utf8(),
            };
            if self.remaining < bytes {
                self.more = true;
                return false;
            }
            self.remaining -= bytes;
            self.text.push(ch);
        }
        true
    }
    fn parts(self) -> Result<(String, Option<usize>)> {
        if self.skip > 0 || self.invalid {
            return Err(invalid("cursor"));
        }
        let next = self.more.then(|| self.start + self.text.len());
        Ok((self.text, next))
    }
    pub(super) fn finish(self, id: &str) -> Result<Value> {
        let (text, next) = self.parts()?;
        Ok(json!({"id":id,"markdown":text,"next_cursor":next}))
    }
    pub(super) fn learned(skill: &Skill, cursor: usize, budget: usize) -> Result<Value> {
        let mut saved = json!(skill);
        if cursor == 0 && saved.to_string().len() <= budget {
            return Ok(saved);
        }
        // Repeat the trigger on every page, reserving its escaped size and
        // enough space for any cursor before splitting the procedure.
        saved["procedure"] = json!("");
        saved["next_cursor"] = json!(usize::MAX);
        let mut page = Self::new(cursor, budget.saturating_sub(saved.to_string().len()));
        page.push(&skill.procedure);
        let (procedure, next) = page.parts()?;
        saved["procedure"] = Value::String(procedure);
        saved["next_cursor"] = json!(next);
        Ok(saved)
    }
}

// Use placeholders in the exact JSON envelope accepted by exec_cli. The
// required fields, including snake_case names, come from the same spec.
fn command(entry: Entry, javascript: bool) -> String {
    let mut out = String::new();
    let spec = entry.spec;
    skill::command(&mut out, None, spec, entry.types, &[]);
    let params = spec
        .params
        .iter()
        .filter(|p| !matches!(p.ty, Type::Optional { .. }))
        .map(|p| {
            (
                p.name.clone(),
                Value::String(format!("<{}>", p.ty.display())),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    let call = json!({"command":{"target":spec.id,"params":params}});
    let _ = writeln!(
        out,
        "Invocation template (replace placeholders with typed values): `exec_cli({call})`\n"
    );
    if javascript {
        let _ = writeln!(
            out,
            "JavaScript template: `await bern.cli({}, {})`\n",
            call["command"]["target"], call["command"]["params"]
        );
    }
    out
}
fn definitions(types: Types<'_>, page: &mut Page) {
    for (name, table) in types.seen {
        let mut part = String::new();
        skill::type_section(&mut part, &name, table);
        if !page.push(&part) {
            break;
        }
    }
}

impl Discovery {
    fn context(&self, app: &ApplicationSkills, entry: Entry, page: &mut Page) {
        match entry.spec.id.as_str() {
            "window.open" => {
                for (id, title) in app.windows {
                    let suffix = if *id == app.primary { " (main)" } else { "" };
                    if !page.push(&format!("- Window kind `{id}`{suffix}: {title}\n")) {
                        break;
                    }
                }
            }
            "ui.set_language" => {
                page.push(&format!(
                    "Interface languages: {}\n",
                    app.languages.join(", ")
                ));
            }
            "ui.inspect" => {
                page.push("Inspect mounted controls first. Use the returned target ID exactly, including any item keys. A hidden, disabled or blocked control refuses an action.\n");
            }
            _ => {}
        }
    }
    fn players(&self, app: &ApplicationSkills, page: &mut Page) {
        for (id, doc) in app.players {
            if !page.push(&format!("- Player `{id}`: {doc}\n")) {
                break;
            }
        }
    }
    pub(super) fn describe(&self, agent: &Agent, child: bool, entry: Entry, page: &mut Page) {
        if !page.push(&command(entry, self.available(agent, child, "javascript"))) {
            return;
        }
        self.context(&agent.application, entry, page);
        if entry.category == "media" {
            self.players(&agent.application, page);
        }
        let mut types = Types::default();
        types.add_spec(entry.spec, entry.types);
        definitions(types, page);
    }

    pub(super) fn chapter(&self, agent: &Agent, child: bool, id: &str, page: &mut Page) {
        let app = &agent.application;
        match id {
            "application" => {
                if let Some(help) = &self.legacy {
                    page.push(help);
                    return;
                }
                page.push(&format!("# {} {}\n\n", app.name, app.version));
                page.push("Use exec_cli with a command string (CLI words and --flags) or a command object (target ID, params with exact field names and an optional session). Omit the executable name. Use commands for a sequential batch of at most 128, stopping on error. Supply typed JSON values, omit optional fields or use null. Use the session ID to disambiguate windows. Check the result before retrying a write.\n\n");
                for (name, doc) in self.metadata(child) {
                    page.push(&format!("- `{name}`: {doc}\n"));
                }
                let mut counts = BTreeMap::new();
                for e in self.entries(child) {
                    *counts.entry((e.namespace(), e.category)).or_insert(0) += 1;
                }
                for ((namespace, category), count) in counts {
                    if !page.push(&format!("- `{namespace}`: {count} {category}\n")) {
                        break;
                    }
                }
            }
            "javascript" => {
                page.push("exec_js takes an asynchronous function body in source. Call await bern.cli(line) or await bern.cli(target, params) and return a JSON value. Use describe_command to check the field types. Every call requires the same permission as exec_cli. No timers (setTimeout/setInterval), network (fetch), shell or filesystem are available.\n");
                if self.has_meta("state") {
                    page.push("Example: `return await bern.cli('state')`\n");
                }
            }
            "plugins" => {
                page.push("Use list_js_plugins to check available modules. install_js_plugin takes a manifest (id, name, description, parameters as a JSON object schema) and source exporting async function run(args). Validate inputs and return JSON. Call run_js_plugin with id and args. set_js_plugin_enabled and remove_js_plugin manage existing modules. Changes require host authorization.\n");
            }
            "state" => {
                page.push("Use `exec_cli({\"command\":\"state\"})` to read revision and values, or filter with `exec_cli({\"command\":{\"target\":\"state\",\"params\":{\"path\":\"<module_or_field>\"}}})` (or `fields: [...]`) to read specific modules, fields, or dotted sub-paths without truncation.\n\n| Field | Type | Meaning |\n| --- | --- | --- |\n");
                for field in &self.state {
                    let mut part = String::new();
                    skill::state_field(&mut part, field);
                    if !page.push(&part) {
                        break;
                    }
                }
            }
            "types" => {
                page.push("JSON types: T? is optional, [T] is a list, int can also be a string of digits.\n\n");
                definitions(self.types(child), page);
            }
            _ => {
                if id == "media" {
                    self.players(app, page);
                }
                for entry in self.entries(child).filter(|e| e.category == id) {
                    if !page.push(&command(entry, self.available(agent, child, "javascript"))) {
                        break;
                    }
                    self.context(app, entry, page);
                }
            }
        }
    }
}
