use crate::{DESCRIPTOR_VERSION, SchemaError, Type, TypeTable, fingerprint_bytes};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Whether a command changes engine state or acts on one UI session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Engine,
    Session,
}

/// Commands perform actions; queries only read and never change state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    #[default]
    Command,
    Query,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Concurrency {
    /// Requests run one after another in arrival order.
    Serial,
    /// Requests start in arrival order, after the commands queued before
    /// them, but answer independently and possibly out of order. Queries
    /// whose providers answer asynchronously use it.
    Overlapping,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Retry {
    /// Resending after an unknown outcome may repeat side effects.
    Never,
    /// Repeating the same request leaves the same final state.
    Idempotent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandPolicy {
    pub concurrency: Concurrency,
    pub retry: Retry,
    pub cancellable: bool,
}

impl Default for CommandPolicy {
    fn default() -> Self {
        Self {
            concurrency: Concurrency::Serial,
            retry: Retry::Never,
            cancellable: false,
        }
    }
}

/// An explicit, collision-checked command line path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalNames {
    /// Sub-command words, for example `["player", "seek"]`.
    pub cli: Vec<String>,
}

impl ExternalNames {
    pub fn derive(namespace: &str, name: &str) -> Self {
        Self {
            cli: vec![namespace.replace('_', "-"), name.replace('_', "-")],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParamSpec {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: Type,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandSpec {
    /// Stable identifier, `namespace.name`.
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
    #[serde(default)]
    pub kind: OperationKind,
    pub scope: Scope,
    pub params: Vec<ParamSpec>,
    pub result: Type,
    /// Error codes the handler may return besides the generic ones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
    pub policy: CommandPolicy,
    pub external: ExternalNames,
    /// State fields a query reads. A query's answer is stale once one of
    /// them changes, so live subscriptions request it again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<String>,
    /// For a command answering another module's event: the event, as
    /// `module.event`. It runs after each command emitting that event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
}

/// Something a module reports so the modules depending on it can react,
/// such as `playback.opened`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventSpec {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
    pub params: Vec<ParamSpec>,
}

impl CommandSpec {
    pub fn is_query(&self) -> bool {
        self.kind == OperationKind::Query
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateField {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: Type,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
    /// `#[content]`: text that is data, shown as it is (see
    /// [`crate::FieldDef::content`]).
    #[serde(default, skip_serializing_if = "is_false")]
    pub content: bool,
    /// `#[stream]`: a high-frequency field read even when `Engine::quiet()`
    /// holds on a wake, so the rest of a large state need not be snapshotted.
    #[serde(default, skip_serializing_if = "is_false")]
    pub stream: bool,
    /// `#[keyed(field)]`: record key field for incremental list updates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyed: Option<String>,
    /// `#[per_session]`: state field isolated per connected UI/WebUI session
    /// rather than shared globally across all clients.
    #[serde(default, skip_serializing_if = "is_false")]
    pub per_session: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The complete, versioned description of one application protocol:
/// its types, read-only state snapshot and command catalog.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolDescriptor {
    pub descriptor_version: u32,
    pub namespace: String,
    /// Catalog version chosen by the application.
    pub version: u32,
    pub types: TypeTable,
    pub state: Vec<StateField>,
    pub commands: Vec<CommandSpec>,
    /// Events this protocol emits, in declaration order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<EventSpec>,
    /// Namespaces of the modules composed into this catalog, in order.
    /// Their commands keep their own namespace in their ids, and each
    /// module's state is the state field of the same name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DescriptorError(pub String);

impl fmt::Display for DescriptorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DescriptorError {}

impl From<SchemaError> for DescriptorError {
    fn from(error: SchemaError) -> Self {
        DescriptorError(error.message)
    }
}

/// Namespaces used by framework-provided session, window and media commands.
pub const RESERVED_NAMESPACES: &[&str] = &["bern", "ui", "window", "session", "media", "modules"];

/// Namespace of the commands switching optional modules on and off.
pub const MODULES_NAMESPACE: &str = "modules";

pub fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !name.ends_with('_')
        && !name.contains("__")
}

impl ProtocolDescriptor {
    pub fn command(&self, id: &str) -> Option<(usize, &CommandSpec)> {
        self.commands
            .iter()
            .enumerate()
            .find(|(_, spec)| spec.id == id)
    }

    /// A name for `command` that is unique in this catalog, for generated
    /// code: the command's own name in the application's namespace, the
    /// namespace and name joined by `_` in a module's, such as
    /// `downloads_add`.
    pub fn command_symbol(&self, command: &CommandSpec) -> String {
        match command.id.strip_suffix(&format!(".{}", command.name)) {
            Some(namespace) if namespace != self.namespace => {
                format!("{namespace}_{}", command.name)
            }
            _ => command.name.clone(),
        }
    }

    pub fn state_index(&self, name: &str) -> Option<usize> {
        self.state.iter().position(|field| field.name == name)
    }

    /// Whether any state field is scoped per session (`#[per_session]`).
    pub fn has_per_session_state(&self) -> bool {
        self.state.iter().any(|field| field.per_session)
    }

    /// Serialize the descriptor as compact JSON for embedding in generated code.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("descriptor serializes")
    }

    /// Reconstruct a descriptor embedded by `#[bern::protocol]`.
    pub fn from_json(json: &str) -> Self {
        serde_json::from_str(json).expect("embedded protocol descriptor is valid JSON")
    }

    /// Stable fingerprint of the full descriptor. Peers compare it during
    /// the handshake so a stale client cannot silently use another catalog.
    pub fn fingerprint(&self) -> u64 {
        fingerprint_bytes(self.to_json().as_bytes())
    }

    pub fn validate(&self) -> Result<(), DescriptorError> {
        if self.descriptor_version != DESCRIPTOR_VERSION {
            return Err(DescriptorError(format!(
                "descriptor version {} is not supported (expected {DESCRIPTOR_VERSION})",
                self.descriptor_version
            )));
        }
        if !valid_name(&self.namespace) {
            return Err(DescriptorError(format!(
                "invalid protocol namespace `{}`; use lower snake case",
                self.namespace
            )));
        }
        for namespace in std::iter::once(&self.namespace).chain(&self.modules) {
            if !valid_name(namespace) {
                return Err(DescriptorError(format!(
                    "invalid module namespace `{namespace}`; use lower snake case"
                )));
            }
            if RESERVED_NAMESPACES.contains(&namespace.as_str()) {
                return Err(DescriptorError(format!(
                    "protocol namespace `{namespace}` is reserved for framework commands"
                )));
            }
        }
        self.types.validate()?;
        let mut state_names = BTreeMap::new();
        for field in &self.state {
            if state_names.insert(&field.name, ()).is_some() {
                return Err(DescriptorError(format!(
                    "state field `{}` is declared twice",
                    field.name
                )));
            }
            self.types.check_type(&field.ty, &mut Vec::new())?;
            if let Some(key_name) = &field.keyed {
                let Type::List { inner } = &field.ty else {
                    return Err(DescriptorError(format!(
                        "state field `{}` sets `#[keyed({key_name})]`, which applies only to a list of records",
                        field.name
                    )));
                };
                let Type::Record { name: rec_name } = inner.as_ref() else {
                    return Err(DescriptorError(format!(
                        "state field `{}` sets `#[keyed({key_name})]`, which applies only to a list of records",
                        field.name
                    )));
                };
                let Some(def) = self.types.record_def(rec_name) else {
                    return Err(DescriptorError(format!(
                        "state field `{}` references unknown record `{rec_name}`",
                        field.name
                    )));
                };
                let Some(key_field) = def.fields.iter().find(|f| &f.name == key_name) else {
                    return Err(DescriptorError(format!(
                        "state field `{}` sets `#[keyed({key_name})]`, which `{rec_name}` does not have",
                        field.name
                    )));
                };
                if !matches!(key_field.ty, Type::Int | Type::Text) {
                    return Err(DescriptorError(format!(
                        "key field `{key_name}` of `{rec_name}` must be `i64` or `String`, found {}",
                        key_field.ty.display()
                    )));
                }
            }
        }
        let mut symbols = BTreeMap::new();
        for command in &self.commands {
            if !valid_name(&command.name) {
                return Err(DescriptorError(format!(
                    "invalid command name `{}`; use lower snake case",
                    command.name
                )));
            }
            let owner = command
                .id
                .strip_suffix(&format!(".{}", command.name))
                .unwrap_or_default();
            let switch = owner == MODULES_NAMESPACE && !self.modules.is_empty();
            if owner != self.namespace
                && !self.modules.iter().any(|module| module == owner)
                && !switch
            {
                return Err(DescriptorError(format!(
                    "command `{}` must use the id `{}.{}`",
                    command.name, self.namespace, command.name
                )));
            }
            if let Some(other) = symbols.insert(self.command_symbol(command), &command.id) {
                if other == &command.id {
                    return Err(DescriptorError(format!(
                        "command `{}` is registered twice",
                        command.id
                    )));
                }
                return Err(DescriptorError(format!(
                    "commands `{other}` and `{}` generate the same binding `{}`",
                    command.id,
                    self.command_symbol(command)
                )));
            }
            let mut params = BTreeMap::new();
            for param in &command.params {
                if params.insert(&param.name, ()).is_some() {
                    return Err(DescriptorError(format!(
                        "command `{}` repeats parameter `{}`",
                        command.id, param.name
                    )));
                }
                self.types.check_type(&param.ty, &mut Vec::new())?;
            }
            self.types.check_type(&command.result, &mut Vec::new())?;
            if !command.reads.is_empty() && !command.is_query() {
                return Err(DescriptorError(format!(
                    "command `{}` declares state reads; only queries do",
                    command.id
                )));
            }
            for field in &command.reads {
                if self.state_index(field).is_none() {
                    return Err(DescriptorError(format!(
                        "query `{}` reads `{field}`, which is not a state field",
                        command.id
                    )));
                }
            }
        }
        check_external_names(self.commands.iter())?;
        Ok(())
    }
}

/// Reject catalogs where two commands would share a CLI path.
pub fn check_external_names<'a>(
    commands: impl IntoIterator<Item = &'a CommandSpec>,
) -> Result<(), DescriptorError> {
    let mut cli = BTreeMap::new();
    for command in commands {
        if let Some(other) = cli.insert(command.external.cli.join(" "), &command.id) {
            return Err(DescriptorError(format!(
                "commands `{other}` and `{}` map to the same CLI command `{}`",
                command.id,
                command.external.cli.join(" ")
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(namespace: &str, name: &str) -> CommandSpec {
        CommandSpec {
            id: format!("{namespace}.{name}"),
            name: name.into(),
            doc: String::new(),
            kind: OperationKind::Command,
            scope: Scope::Engine,
            params: vec![],
            result: Type::Unit,
            errors: vec![],
            policy: CommandPolicy::default(),
            external: ExternalNames::derive(namespace, name),
            reads: vec![],
            on: None,
        }
    }

    fn descriptor(commands: Vec<CommandSpec>) -> ProtocolDescriptor {
        ProtocolDescriptor {
            modules: Vec::new(),
            events: Vec::new(),
            descriptor_version: DESCRIPTOR_VERSION,
            namespace: "player".into(),
            version: 1,
            types: TypeTable::default(),
            state: vec![],
            commands,
        }
    }

    #[test]
    fn external_names_follow_the_documented_mapping() {
        let names = ExternalNames::derive("player", "seek_to");
        assert_eq!(names.cli, vec!["player", "seek-to"]);
        assert_eq!(
            serde_json::to_value(&names).unwrap(),
            serde_json::json!({"cli": ["player", "seek-to"]})
        );
    }

    #[test]
    fn duplicate_commands_and_name_collisions_fail() {
        assert!(
            descriptor(vec![command("player", "seek"), command("player", "seek")])
                .validate()
                .is_err()
        );
        let mut clash = command("player", "pause");
        clash.external.cli = vec!["player".into(), "seek".into()];
        assert!(
            descriptor(vec![command("player", "seek"), clash])
                .validate()
                .is_err()
        );
        descriptor(vec![command("player", "seek"), command("player", "pause")])
            .validate()
            .unwrap();
    }

    #[test]
    fn binding_collisions_depend_on_the_generated_method_not_the_cli_path() {
        let mut catalog = descriptor(vec![
            command("player", "queue_add"),
            command("player_queue", "add"),
        ]);
        catalog.modules.push("player_queue".into());
        // Shell commands use their short name: `queue_add` and `player_queue_add`.
        catalog.validate().unwrap();

        // As two modules, their CLI paths still differ, but their bindings do not.
        catalog.namespace = "shell".into();
        catalog.modules.push("player".into());
        assert_eq!(
            catalog.validate().unwrap_err().0,
            "commands `player.queue_add` and `player_queue.add` generate the same binding `player_queue_add`"
        );
    }

    #[test]
    fn only_queries_read_declared_state_fields() {
        let mut query = command("player", "search");
        query.kind = OperationKind::Query;
        query.reads = vec!["position_ms".into()];
        let mut with_state = descriptor(vec![query.clone()]);
        with_state.state.push(StateField {
            name: "position_ms".into(),
            ty: Type::Int,
            doc: String::new(),
            content: false,
            stream: false,
            keyed: None,
            per_session: false,
        });
        with_state.validate().unwrap();
        // Unknown field.
        assert!(descriptor(vec![query.clone()]).validate().is_err());
        // A command cannot declare reads.
        let mut command_reads = with_state.clone();
        command_reads.commands[0].kind = OperationKind::Command;
        assert!(command_reads.validate().is_err());
    }

    #[test]
    fn fingerprint_changes_with_catalog() {
        let a = descriptor(vec![command("player", "seek")]);
        let b = descriptor(vec![command("player", "pause")]);
        assert_ne!(a.fingerprint(), b.fingerprint());
        assert_eq!(a.fingerprint(), a.clone().fingerprint());
    }

    #[test]
    fn json_round_trip_preserves_full_descriptor() {
        use crate::{EnumDef, FieldDef, LocalizedText, RecordDef, VariantDef};
        let mut query = command("player", "search");
        query.doc = "Search items".into();
        query.kind = OperationKind::Query;
        query.params.push(ParamSpec {
            name: "limit".into(),
            ty: Type::optional(Type::Int),
            doc: "Max results".into(),
        });
        query.result = Type::list(Type::Record {
            name: "Entry".into(),
        });
        query.errors = vec!["invalid_query".into()];
        query.policy = CommandPolicy {
            concurrency: Concurrency::Overlapping,
            retry: Retry::Idempotent,
            cancellable: true,
        };
        query.reads = vec!["items".into()];
        let mut handler = command("player", "refresh");
        handler.on = Some("sync.done".into());

        let mut label = LocalizedText::new([("en", "Active"), ("zh-Hans", "启用")]);
        label.key = "Mode.Active".into();
        label.params = vec!["count".into()];

        let full = ProtocolDescriptor {
            descriptor_version: DESCRIPTOR_VERSION,
            namespace: "player".into(),
            version: 3,
            types: TypeTable {
                enums: vec![EnumDef {
                    name: "Mode".into(),
                    variants: vec![VariantDef {
                        name: "Active".into(),
                        fields: vec![FieldDef {
                            name: "note".into(),
                            ty: Type::Text,
                            doc: "User note".into(),
                            content: true,
                        }],
                        label: Some(label),
                    }],
                }],
                records: vec![RecordDef {
                    name: "Entry".into(),
                    fields: vec![FieldDef {
                        name: "id".into(),
                        ty: Type::Text,
                        doc: String::new(),
                        content: true,
                    }],
                }],
            },
            state: vec![StateField {
                name: "items".into(),
                ty: Type::list(Type::Record {
                    name: "Entry".into(),
                }),
                doc: "Loaded items".into(),
                content: false,
                stream: true,
                keyed: Some("id".into()),
                per_session: true,
            }],
            commands: vec![query, handler],
            events: vec![EventSpec {
                name: "updated".into(),
                doc: "Emitted on update".into(),
                params: vec![ParamSpec {
                    name: "revision".into(),
                    ty: Type::Int,
                    doc: String::new(),
                }],
            }],
            modules: vec!["sync".into()],
        };

        let json = full.to_json();
        let decoded = ProtocolDescriptor::from_json(&json);
        assert_eq!(decoded, full);
        assert_eq!(decoded.fingerprint(), full.fingerprint());
    }
}
