//! A Mockito stubbing of a method Mockito cannot intercept: `when(x.m())`
//! and `given(x.m())` where the resolved `m` is final or static.
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// What the check reads: the call target, with its modifiers.
pub fn need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

fn callee(expression: &SyntaxNode) -> Option<(Option<&SyntaxNode>, String)> {
    let call = expression.children.iter().find(|part| part.kind == "methodCall")?;
    let name = call.children.first().map(text)?;
    let receiver = expression.children.first().filter(|part| part.kind == "expression");
    Some((receiver, name))
}

fn is_mockito_entry(expression: &SyntaxNode, names: &[&str]) -> bool {
    callee(expression).is_some_and(|(receiver, name)| {
        names.contains(&name.as_str()) && receiver.is_none_or(|qualifier| matches!(text(qualifier).as_str(), "Mockito" | "BDDMockito" | "org.mockito.Mockito" | "org.mockito.BDDMockito"))
    })
}

fn cannot_intercept(target: &CallTarget) -> bool {
    target.is_final == Some(true) || target.is_static
}

fn stubbed_call(expression: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    is_mockito_entry(expression, &["when", "given"])
        && matches!(call_arguments(expression).as_slice(), [inner] if types.call_target(&inner.span).is_some_and(cannot_intercept))
}

/// A Mockito call that stubs a final or static method.
pub fn mocked_final_or_static_method() -> TypedFind {
    Box::new(|root, types| {
        if !kids(root, "importDeclaration").into_iter().any(|import| text(import).contains("org.mockito")) {
            return Vec::new();
        }
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| stubbed_call(visit.node, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}
