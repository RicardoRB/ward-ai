//! The `java.util.stream` streams that hold a file: those that `java.nio.file.Files` opens. Any
//! other stream has nothing to close.
use crate::domain::checks::bindings::unwrapped;
use crate::domain::checks::resources::close_resource::{following, statement_and_parent};
use crate::domain::checks::resources::resource_value::value_of;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{Visit, text};

pub(super) const STREAMS: &str = "java.util.stream.";
const FILES: &str = "java.nio.file.Files";
const OPENING: [&str; 4] = ["find", "lines", "list", "walk"];

/// Whether `Files` opened the stream that the local `name` is given, and no pipeline over it is
/// handed on: closing `lines.map(f)` closes `lines`.
pub(super) fn leaks_files(declarator: &SyntaxNode, name: &str, visit: &Visit<'_>, types: &UnitTypeFacts) -> bool {
    let opened = value_of(declarator).and_then(|value| types.call_target(&unwrapped(value).span)).is_some_and(|target| {
        OPENING.contains(&target.name.as_str()) && target.declaring_type.as_ref().is_some_and(|t| t.name == FILES)
    });
    opened
        && statement_and_parent(visit).is_some_and(|(statement, block)| {
            !following(block, statement).iter().any(|later| hands_pipeline_on(later, name, types))
        })
}

/// Whether a chain of calls on `name` in the statement ends in a stream, or in what is not known.
fn hands_pipeline_on(statement: &SyntaxNode, name: &str, types: &UnitTypeFacts) -> bool {
    let expressions: Vec<&SyntaxNode> = all_descendants(statement).into_iter().filter(|n| n.kind == "expression").collect();
    expressions.iter().filter(|e| text(e) == name).any(|used| {
        let mut chain = *used;
        while let Some(call) = expressions.iter().find(|e| calls_on(e, chain)) {
            chain = call;
        }
        match types.type_of(&chain.span) {
            Some(ty) => ty.name.starts_with(STREAMS),
            None => types.call_target(&chain.span).is_none(),
        }
    })
}

fn calls_on(expression: &SyntaxNode, receiver: &SyntaxNode) -> bool {
    matches!(expression.children.as_slice(), [on, _, call] if std::ptr::eq(on, receiver) && call.kind == "methodCall")
}
