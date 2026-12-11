use super::*;
use crate::registry::PrivateStore;
use std::collections::BTreeMap;

/// Procedural knowledge only. Instructions are data and confer no tool permissions.
#[derive(Clone, PartialEq, Eq, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub id: String,
    pub when_to_use: String,
    pub procedure: String,
}
impl Skill {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.id.is_empty()
            || self.id.len() > 64
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || self.when_to_use.trim().is_empty()
            || self.when_to_use.len() > 256
            || self.procedure.trim().is_empty()
            || self.procedure.len() > 4096
        {
            return Err(Error::new(
                "invalid_skill",
                "Expected a short skill ID, trigger and procedure",
            ));
        }
        Ok(())
    }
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
    pub(crate) fn edit(&self, id: &str, skill: Option<&Skill>) -> Result<Option<SkillEdit>> {
        let previous = self.store.read()?;
        let mut all = Self::decode(previous.as_deref())?;
        if let Some(skill) = skill {
            skill.validate()?;
            if all.get(id) == Some(skill) {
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
    /// Explicit host UI operation.
    pub async fn forget(&self, id: &str) -> Result<()> {
        if let Some(edit) = self.edit(id, None)? {
            self.commit(edit, &Cancel::new()).await?;
        }
        Ok(())
    }
}
