//! Reports a call of React's `forwardRef`, which a component no longer needs once `ref` is a prop.
//! The call counts when `forwardRef` is the import from a React module, or `React.forwardRef`:
//! another function of that name, such as a library's own, is not React's.
use super::fragments::{react_module, references_by_start};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::NameReference;
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const EXPRESSION: &str = "singleExpression";
const ARGUMENTS: &str = "arguments";
const FORWARD_REF: &str = "forwardRef";
const REACT_GLOBAL: &str = "React";

/// Reports a `forwardRef` call of React, at the call.
#[derive(Debug, Clone)]
pub struct ForwardRefCheck(pub String);

impl RuleCheck for ForwardRefCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(view) = views.scopes.as_ref() else {
            return Vec::new();
        };
        let by_start = references_by_start(view.scopes());
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| calls_react_forward_ref(visit.node, &by_start))
            .map(|visit| RuleMatch::at(visit.node.span, self.0.clone()))
            .collect()
    }
}

fn calls_react_forward_ref(
    call: &SyntaxNode,
    by_start: &std::collections::BTreeMap<usize, &NameReference>,
) -> bool {
    let [callee, arguments] = call.children.as_slice() else {
        return false;
    };
    if callee.kind != EXPRESSION || arguments.kind != ARGUMENTS {
        return false;
    }
    let binding = by_start
        .get(&callee.span.start_offset())
        .and_then(|reference| reference.resolved.as_ref());
    let written = text(callee);
    match written.split_once('.') {
        None => {
            written == FORWARD_REF
                && binding.is_some_and(|binding| {
                    react_module(binding)
                        && binding
                            .origin
                            .as_ref()
                            .is_some_and(|origin| origin.member == FORWARD_REF)
                })
        }
        Some((object, member)) => {
            member == FORWARD_REF && binding.map_or(object == REACT_GLOBAL, react_module)
        }
    }
}
