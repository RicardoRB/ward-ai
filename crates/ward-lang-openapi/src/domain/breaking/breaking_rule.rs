//! One breaking-change check.
use super::{BreakingFinding, DocumentPair};

/// The prefix of every breaking-change rule id.
pub const PREFIX: &str = "ward:openapi/";

type Check = Box<dyn Fn(&DocumentPair) -> Vec<BreakingFinding> + Send + Sync>;

/// One breaking-change check: the findings of one oasdiff error-level check between two documents.
pub struct BreakingRule {
    id: String,
    check: Check,
}

impl BreakingRule {
    /// A rule for the oasdiff check `check_id`.
    pub fn new(
        check_id: &str,
        check: impl Fn(&DocumentPair) -> Vec<BreakingFinding> + Send + Sync + 'static,
    ) -> Self {
        Self {
            id: format!("{PREFIX}{check_id}"),
            check: Box::new(check),
        }
    }

    /// The rule id, `ward:openapi/<oasdiff check id>`.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The findings of this rule in `pair`, in the order of the base document.
    #[must_use]
    pub fn check(&self, pair: &DocumentPair) -> Vec<BreakingFinding> {
        (self.check)(pair)
    }
}
