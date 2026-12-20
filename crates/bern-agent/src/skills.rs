use super::*;
use crate::registry::PrivateStore;
use std::collections::BTreeMap;

/// Immutable information supplied by the generated engine. The command and
/// type definitions stay in the live CLI catalog. Each pair holds an ID and
/// a title, player description or complete developer-authored Markdown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApplicationSkills {
    pub name: &'static str,
    pub version: &'static str,
    pub windows: &'static [(&'static str, &'static str)],
    pub primary: &'static str,
    pub languages: &'static [&'static str],
    pub players: &'static [(&'static str, &'static str)],
    pub developer: &'static [(&'static str, &'static str)],
}

/// Procedural knowledge only. Instructions are data and confer no tool permissions.
#[derive(Clone, PartialEq, Eq, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub id: String,
    pub when_to_use: String,
    pub procedure: String,
}
impl Skill {
    fn automatic_candidate(&self, saved: &BTreeMap<String, Skill>) -> bool {
        fn normalized(text: &str) -> String {
            text.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect()
        }
        let procedure = normalized(&self.procedure);
        if procedure.is_empty()
            || saved.contains_key(&self.id)
            || saved
                .values()
                .any(|s| normalized(&s.procedure) == procedure)
        {
            return false;
        }
        // A conservative backstop for obvious secrets, paths and instance IDs.
        let text =
            format!("{}\n{}\n{}", self.id, self.when_to_use, self.procedure).to_ascii_lowercase();
        let sensitive = [
            "\\", "/", "@", "api_key", "api key", "api-key", "bearer ", "token", "cookie",
            "password", "私钥", "密码", "密钥", "令牌",
        ];
        !sensitive.iter().any(|marker| text.contains(marker))
            && !text
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                .any(|word| {
                    word.starts_with("sk-")
                        || (word.len() >= 32
                            && word.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
                })
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.id.is_empty()
            || self.id.len() > 64
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(Error::new(
                "invalid_skill",
                "Skill ID must be 1–64 lowercase ASCII letters, digits, or hyphens ([a-z0-9-])",
            ));
        }
        if self.when_to_use.trim().is_empty() || self.when_to_use.len() > 256 {
            return Err(Error::new(
                "invalid_skill",
                "when_to_use must be non-empty and at most 256 bytes",
            ));
        }
        if self.procedure.trim().is_empty() || self.procedure.len() > 4096 {
            return Err(Error::new(
                "invalid_skill",
                "procedure must be non-empty and at most 4096 bytes",
            ));
        }
        Ok(())
    }
}

/// Normalize a user- or model-supplied learned skill ID.
///
/// Accepts bare slugs (`my-workflow`) as well as the `learned:` prefix
/// (`learned:my-workflow`), and rejects read-only `builtin:` / `developer:` IDs.
pub(crate) fn normalize_learned_id(raw: &str) -> Result<&str> {
    let id = raw.trim().trim_matches('`').trim();
    if id.starts_with("builtin:") || id.starts_with("developer:") {
        return Err(Error::new(
            "readonly_skill",
            "Built-in and developer skills are read-only; choose a lowercase slug ID for a learned skill",
        ));
    }
    Ok(id.strip_prefix("learned:").unwrap_or(id))
}
pub struct Skills {
    store: Arc<dyn SnapshotStore>,
}
pub(crate) struct SkillEdit {
    previous: Option<Vec<u8>>,
    next: Vec<u8>,
}
impl Skills {
    pub fn application() -> Result<Self> {
        Ok(Self::open(Arc::new(PrivateStore::application("skills")?)))
    }
    pub fn open(store: Arc<dyn SnapshotStore>) -> Self {
        Self { store }
    }
    fn decode(bytes: Option<&[u8]>) -> Result<BTreeMap<String, Skill>> {
        let Some(bytes) = bytes else {
            return Ok(BTreeMap::new());
        };
        let invalid = || Error::new("invalid_skill", "Saved skill registry is invalid");
        if bytes.len() > 256 * 1024 {
            return Err(invalid());
        }
        let all: BTreeMap<String, Skill> = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        if all.len() > 32 {
            return Err(invalid());
        }
        for (key, skill) in &all {
            skill.validate()?;
            if *key != skill.id {
                return Err(invalid());
            }
        }
        Ok(all)
    }
    pub fn list(&self) -> Result<BTreeMap<String, Skill>> {
        Self::decode(self.store.read()?.as_deref())
    }
    pub(crate) fn edit(
        &self,
        id: &str,
        skill: Option<&Skill>,
        automatic: bool,
    ) -> Result<Option<SkillEdit>> {
        let previous = self.store.read()?;
        let mut all = Self::decode(previous.as_deref())?;
        if let Some(skill) = skill {
            skill.validate()?;
            // Check the exact snapshot that commit will compare and replace.
            if all.get(id) == Some(skill) || (automatic && !skill.automatic_candidate(&all)) {
                return Ok(None);
            }
            if all.len() >= 32 && !all.contains_key(id) {
                return Err(Error::new("skill_limit", "Remove an existing skill first"));
            }
            all.insert(id.into(), skill.clone());
        } else if all.remove(id).is_none() {
            return Ok(None);
        }
        let next =
            serde_json::to_vec(&all).map_err(|e| Error::new("skill_storage", e.to_string()))?;
        if next.len() > 256 * 1024 {
            return Err(Error::new("skill_limit", "Saved skill registry is full"));
        }
        Ok(Some(SkillEdit { previous, next }))
    }
    pub(crate) async fn commit(&self, edit: SkillEdit, cancel: &Cancel) -> Result<()> {
        #[cfg(target_arch = "wasm32")]
        let _lease = if self.store.needs_browser_lock() {
            Some(crate::registry::web_lock::acquire("skills").await?)
        } else {
            None
        };
        cancel.check()?;
        self.store.replace(edit.previous.as_deref(), &edit.next)
    }
    /// Explicit host UI operation to add or update a saved skill.
    pub async fn save(&self, skill: Skill) -> Result<()> {
        if let Some(edit) = self.edit(&skill.id, Some(&skill), false)? {
            self.commit(edit, &Cancel::new()).await?;
        }
        Ok(())
    }
    /// Explicit host UI operation.
    pub async fn forget(&self, id: &str) -> Result<()> {
        if let Some(edit) = self.edit(id, None, false)? {
            self.commit(edit, &Cancel::new()).await?;
        }
        Ok(())
    }
}
