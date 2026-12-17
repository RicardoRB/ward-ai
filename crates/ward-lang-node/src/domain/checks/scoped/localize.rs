//! The check of `$localize` messages that carry no metadata.

use super::support::{ViewedCheck, covers};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::UnitScopes;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const TAG: &str = "$localize";

/// Reports a message tagged with the global `$localize` whose text does not open with a metadata
/// block (`:description:`), so the translators get no context. A file that declares its own
/// `$localize` is left alone.
#[derive(Debug, Clone)]
pub struct LocalizeMetadataCheck {
    message: String,
}

impl LocalizeMetadataCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// Whether the first character of the message is the colon that opens the metadata.
fn opens_with_metadata(template: &SyntaxNode) -> bool {
    leaves(template)
        .into_iter()
        .find(|token| token.kind == "TemplateStringAtom" || token.kind == "TemplateStringStartExpression")
        .is_some_and(|token| token.kind == "TemplateStringAtom" && leaf_text(token) == ":")
}

fn is_global_tag(scopes: &UnitScopes, tag: &SyntaxNode) -> bool {
    text(tag) == TAG
        && scopes
            .unresolved()
            .iter()
            .any(|reference| reference.name == TAG && covers(&tag.span, &reference.span))
}

impl ViewedCheck for LocalizeMetadataCheck {
    fn scoped(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        view: &ward_analysis_engine::domain::check::ScopeView,
    ) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        visits(root, &|kind| kind == "singleExpression")
            .into_iter()
            .filter_map(|visit| match visit.node.children.as_slice() {
                [tag, template] if template.kind == "templateStringLiteral" => Some((tag, template)),
                _ => None,
            })
            .filter(|(tag, template)| is_global_tag(scopes, tag) && !opens_with_metadata(template))
            .map(|(_, template)| RuleMatch::at(template.span, self.message.clone()))
            .collect()
    }
}
