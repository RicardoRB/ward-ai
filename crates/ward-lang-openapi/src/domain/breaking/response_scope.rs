//! One operation of both documents and the id a finding about it gets.
use super::operation_index::{self, Op};
use super::{BreakingFinding, BreakingRule, DocumentPair, named_parts};
use crate::domain::document::DocNode;

const RESPONSES: &str = "responses";

/// One operation of both documents and the id a finding about it gets.
pub struct ResponseScope<'a> {
    /// The two documents.
    pub pair: &'a DocumentPair,
    /// The operation of the base.
    pub base: &'a Op,
    /// The operation of the revision.
    pub now: &'a Op,
    id: &'a str,
}

/// A response of the base and the one with the same status in the revision.
pub struct Answer {
    /// The status code.
    pub code: String,
    /// The response of the base.
    pub base: DocNode,
    /// The response of the revision.
    pub revision: DocNode,
}

/// A rule that runs `check` on every operation both documents have.
pub fn rule(
    id: &'static str,
    check: impl Fn(&ResponseScope) -> Vec<BreakingFinding> + Send + Sync + 'static,
) -> BreakingRule {
    BreakingRule::new(id, move |pair| {
        operation_index::each(pair, |base, now| {
            check(&ResponseScope {
                pair,
                base,
                now,
                id,
            })
        })
    })
}

impl ResponseScope<'_> {
    /// The responses of the base that the revision also has, by status.
    #[must_use]
    pub fn answers(&self) -> Vec<Answer> {
        let (base, revision) = (&self.pair.base, &self.pair.revision);
        let mut answers = Vec::new();
        for code in named_parts::entries(base, &self.base.node, RESPONSES) {
            if let Some(other) = named_parts::entry(revision, &self.now.node, RESPONSES, &code.key) {
                answers.push(Answer {
                    base: base.resolve(&code.value).clone(),
                    revision: revision.resolve(&other).clone(),
                    code: code.key,
                });
            }
        }
        answers
    }

    /// A finding of this scope's id at `node`.
    #[must_use]
    pub fn at(&self, node: &DocNode, message: &str) -> BreakingFinding {
        BreakingFinding::on(self.id, &self.now.method, &self.now.path, node, message)
    }
}
