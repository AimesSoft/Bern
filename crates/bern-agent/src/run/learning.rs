//! A turn owns its evidence. Neither history nor a child task can qualify another turn.
use super::*;
use std::{
    collections::{HashSet, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
};

/// Host semantics for a resolved command. These never grant permission to execute it.
pub enum SkillStep<'a> {
    /// Count a query as a lookup and a mutation as a change.
    Default,
    /// A queued job or other operation whose outcome is still unknown.
    Ignore,
    /// The same target and payload must be validated before commit.
    Preview(&'a Value),
    Commit(&'a Value),
    /// An undo or another operation that disqualifies this turn.
    Discard,
}

#[derive(Clone, Copy)]
pub(super) enum Intent {
    Skip,
    Automatic,
    Requested,
}

impl Intent {
    pub(super) fn from_prompt(prompt: &str) -> Self {
        let text = prompt.trim().to_ascii_lowercase().replace('’', "'");
        // Only an explicit instruction may promote a lookup. Describing a
        // future situation or asking about a previous note is not enough.
        // Treat a negation and a memory verb in the same clause conservatively,
        // including qualifiers such as "automatically".
        let negated = |prefixes: &[&str], verbs: &[&str]| {
            text.split(['，', '。', '！', '？', ',', '.', '!', '?', '\n'])
                .any(|clause| {
                    prefixes.iter().any(|prefix| {
                        clause
                            .split_once(prefix)
                            .is_some_and(|(_, rest)| verbs.iter().any(|verb| rest.contains(verb)))
                    })
                })
        };
        if text.contains("仅限本次")
            || negated(&["不", "别", "勿"], &["记", "存", "学习"])
            || negated(
                &["don't ", "do not ", "never "],
                &["remember", "save", "learn", "record", "notes"],
            )
        {
            return Self::Skip;
        }
        let instruction = [
            "记住这个",
            "记住以下",
            "记住：",
            "记住:",
            "请记住",
            "帮我记住",
            "记下这个",
            "请记下",
        ]
        .iter()
        .any(|prefix| text.starts_with(prefix))
            || [
                "写进技能",
                "写入技能",
                "写到技能",
                "保存为技能",
                "存为技能",
                "存成技能",
                "保存到技能",
                "创建技能",
                "新增技能",
                "更新技能",
                "save as a skill",
                "save as skill",
                "save this skill",
                "save to skills",
                "write to skills",
                "write this to a skill",
                "add a skill",
                "update the skill",
            ]
            .iter()
            .any(|phrase| text.contains(phrase))
            || ["remember this", "remember to", "please remember"]
                .iter()
                .any(|prefix| {
                    text.strip_prefix(prefix)
                        .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
                });
        if instruction && !text.ends_with(['?', '？', '吗', '么']) {
            Self::Requested
        } else {
            Self::Automatic
        }
    }
}

pub(super) enum Step {
    Lookup,
    Change,
    Preview(u64, u64),
    InvalidPreview(u64, u64),
    Commit(u64, u64),
    Discard,
}

fn key(value: impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    value.hash(&mut hash);
    hash.finish()
}

impl Step {
    pub(super) fn resolve(call: &CliCall, read_only: bool, step: SkillStep<'_>) -> Option<Self> {
        let target = || key((&call.target, &call.session));
        Some(match step {
            SkillStep::Ignore => return None,
            SkillStep::Default if call.kind == CliTargetKind::Help => return None,
            SkillStep::Default if read_only => Self::Lookup,
            SkillStep::Default => Self::Change,
            SkillStep::Preview(data) => Self::Preview(target(), key(data)),
            SkillStep::Commit(data) => Self::Commit(target(), key(data)),
            SkillStep::Discard => Self::Discard,
        })
    }
}

#[derive(Default)]
pub(super) struct Turn {
    pub(super) evidence: VecDeque<Value>,
    pub(super) explicit_skill_write: bool,
    previews: HashSet<(u64, u64)>,
    failed_preview: Option<(u64, u64)>,
    performed: bool,
    verified: bool,
    blocked: bool,
}

impl Turn {
    pub(super) fn record_explicit_skill_write(&mut self) {
        self.explicit_skill_write = true;
    }

    pub(super) fn observe(&mut self, name: &str, ok: bool, steps: &[Step]) {
        // Scripts can catch denied commands and return success. Their side
        // effects cannot be verified from a top-level tool result.
        if matches!(name, "exec_js" | "run_js_plugin") {
            self.blocked = true;
            return;
        }
        if !ok {
            // Failed batches can have partially applied changes. Only a single
            // failed validation can be recovered by correcting its input.
            if let [Step::InvalidPreview(target, data)] = steps {
                self.failed_preview = Some((*target, *data));
            } else {
                self.blocked = true;
            }
            return;
        }
        if name != "exec_cli" {
            self.performed = true;
        }
        for step in steps {
            match step {
                Step::Lookup => {}
                Step::Change => self.verified |= self.performed,
                Step::Preview(target, data) => {
                    if self
                        .failed_preview
                        .is_some_and(|(t, d)| t == *target && d != *data)
                    {
                        self.verified = true;
                        self.failed_preview = None;
                    }
                    self.previews.insert((*target, *data));
                }
                Step::Commit(target, data) => {
                    if self.previews.contains(&(*target, *data)) {
                        self.verified = true;
                    } else {
                        self.blocked = true;
                    }
                }
                Step::Discard | Step::InvalidPreview(..) => self.blocked = true,
            }
            self.performed = true;
        }
    }

    pub(super) fn eligible(&self, intent: Intent) -> bool {
        !self.blocked
            && self.failed_preview.is_none()
            && match intent {
                Intent::Skip => false,
                Intent::Automatic => self.verified,
                Intent::Requested => self.performed,
            }
    }
}
