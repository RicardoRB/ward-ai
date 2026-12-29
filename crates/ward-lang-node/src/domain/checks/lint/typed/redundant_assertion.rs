//! The check of an `as` assertion to the type the expression already has.

use super::declared::is_narrowed;
use super::{EXPRESSION, TypedFind, is_untyped, type_of};
use crate::domain::checks::lint::text::{is_token, nodes_of, text_of};
use crate::domain::checks::written::syntax::{joined, unwrap};
use crate::domain::checks::written::Written;
use std::cell::OnceCell;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{ScopeView, UnitViews, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports an `as` assertion to the type the expression already has. Where the facts type the
/// expression, their type decides; for a call typed `any` or `unknown`, only a return type that is
/// declared so decides, as the facts infer `any` from a body whose overloads they cannot follow.
/// Where the facts give no type, the annotation the file writes for a name decides.
#[derive(Debug, Clone)]
pub struct UnnecessaryAssertionCheck {
    message: String,
}

/// An assertion `value as target`.
struct Assertion<'a> {
    value: &'a SyntaxNode,
    target: &'a SyntaxNode,
}

/// The unit that one run reads.
struct Unit<'a, 't> {
    root: &'a SyntaxNode,
    types: &'t UnitTypeFacts,
    view: Option<&'a ScopeView>,
    written: OnceCell<Written<'a>>,
}

impl<'a> Unit<'a, '_> {
    fn written(&self) -> &Written<'a> {
        self.written.get_or_init(|| Written::new(self.root, self.view))
    }

    fn changes_nothing(&self, assertion: &Assertion<'a>) -> bool {
        let target = text_of(assertion.target);
        match type_of(self.types, assertion.value) {
            Some(known) if known.display() != target => false,
            Some(known) => !is_untyped(known) || self.declares_untyped(assertion.value, &target),
            None => self.written_as(assertion, &target),
        }
    }

    /// Whether the result of a call, or of an awaited call, is declared to be the `any` or
    /// `unknown` it is asserted to; an expression that is no call is what its type says.
    fn declares_untyped(&self, value: &'a SyntaxNode, target: &str) -> bool {
        let value = unwrap(value);
        let (call, declared) = match value.children.as_slice() {
            [operator, operand] if is_token(Some(operator), "await") => (unwrap(operand), format!("Promise<{target}>")),
            _ => (value, target.to_owned()),
        };
        let Some(callee) = callee_of(call) else { return true };
        let by_fact = self.types.call_target(&call.span).and_then(|target| target.return_type.as_ref());
        match by_fact {
            Some(returns) => returns.display() == declared || returns.display() == target,
            None => self.written().signature_of(callee).and_then(|signature| signature.returns).is_some_and(|returns| returns == declared),
        }
    }

    /// Whether a name is annotated with exactly the asserted type, which is no union that a test
    /// could have narrowed.
    fn written_as(&self, assertion: &Assertion<'a>, target: &str) -> bool {
        let name = unwrap(assertion.value);
        if name.kind != "Identifier" || target.contains('|') || is_narrowed(self.root, &joined(name)) {
            return false;
        }
        self.written().annotation_of(name).is_some_and(|ty| ty == target)
    }
}

/// The callee of a call or a `new`.
fn callee_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [callee, arguments] if arguments.kind == super::ARGUMENTS => Some(callee),
        [new, callee, ..] if is_token(Some(new), "new") => Some(callee),
        _ => None,
    }
}

/// The parts of `left as right`.
fn assertion_parts(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    match node.children.as_slice() {
        [value, operator, target] if is_token(Some(operator), "as") => Some((value, target)),
        _ => None,
    }
}

/// The spans of the assertions to `unknown` or `any` that are the value of another assertion, the
/// double assertion `x as unknown as T`: the middle step changes what the outer one may name.
fn double_assertion_steps(root: &SyntaxNode) -> BTreeSet<Span> {
    nodes_of(root, EXPRESSION)
        .into_iter()
        .filter_map(assertion_parts)
        .map(|(value, _)| value)
        .filter(|value| assertion_parts(value).is_some_and(|(_, ty)| matches!(text_of(ty).as_str(), "unknown" | "any")))
        .map(|value| value.span)
        .collect()
}

impl UnnecessaryAssertionCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn found(&self, root: &SyntaxNode, types: &UnitTypeFacts, view: Option<&ScopeView>) -> Vec<RuleMatch> {
        let steps = double_assertion_steps(root);
        let unit = Unit { root, types, view, written: OnceCell::new() };
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| !steps.contains(&visit.node.span))
            .filter(|visit| {
                assertion_parts(visit.node)
                    .is_some_and(|(value, target)| unit.changes_nothing(&Assertion { value, target }))
            })
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}

impl TypedFind for UnnecessaryAssertionCheck {
    /// A call's declared result comes with the call fact.
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type, FactKind::Call]
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.found(root, types, None)
    }

    fn find_viewed(&self, root: &SyntaxNode, types: &UnitTypeFacts, views: &UnitViews) -> Vec<RuleMatch> {
        self.found(root, types, views.scopes.as_ref())
    }
}
