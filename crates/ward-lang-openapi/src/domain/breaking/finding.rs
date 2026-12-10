//! One breaking change found between a base and a revision document.
use super::breaking_rule::PREFIX;
use crate::domain::document::DocNode;

/// One breaking change found between a base and a revision document.
#[derive(Debug, Clone)]
pub struct BreakingFinding {
    rule_id: String,
    message: String,
    method: String,
    path: String,
    at: DocNode,
}

impl BreakingFinding {
    /// A finding of the check `check_id` (without the `ward:openapi/` prefix); `method` and `path`
    /// are empty when there is no operation; `at` is the node of the revision it points at.
    #[must_use]
    pub fn new(check_id: &str, message: String, method: &str, path: &str, at: &DocNode) -> Self {
        Self {
            rule_id: format!("{PREFIX}{check_id}"),
            message,
            method: method.to_owned(),
            path: path.to_owned(),
            at: at.clone(),
        }
    }

    /// A finding about an operation, whose message starts with `METHOD path: `.
    #[must_use]
    pub fn on(check_id: &str, method: &str, path: &str, at: &DocNode, message: &str) -> Self {
        Self::new(check_id, format!("{method} {path}: {message}"), method, path, at)
    }

    /// The id of the rule, `ward:openapi/<oasdiff check id>`.
    #[must_use]
    pub fn rule_id(&self) -> &str {
        &self.rule_id
    }

    /// Names the operation or component and says what changed.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The upper-case HTTP method of the operation, or empty when there is none.
    #[must_use]
    pub fn method(&self) -> &str {
        &self.method
    }

    /// The path of the operation, or empty when there is none.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The node of the revision document the finding points at; for a removal, the nearest
    /// enclosing node that still exists.
    #[must_use]
    pub fn at(&self) -> &DocNode {
        &self.at
    }
}
