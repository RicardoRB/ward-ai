//! Checks on the type of a lock or of the operands of an identity comparison.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::equality::identity_operands::identity_is_meant;
use crate::domain::checks::equality::identity_shortcut::{only_when_null, shortcut_before_content};
use crate::domain::checks::equality::identity_types::{equals_is_identity, equals_is_unknown};
use crate::domain::checks::finder_checks::TypedFind;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const SYNCHRONIZED: &str = "'synchronized'";
const OPERANDS: usize = 3;
const RIGHT: usize = 2;
const METHOD: &str = "methodDeclaration";
const IDENTIFIER: &str = "identifier";
const EQUALS: &str = "equals";
const ANY: &str = "*";
const CLASS: &str = "java.lang.Class";
const ENUM: &str = "java.lang.Enum";
const THREAD: &str = "java.lang.Thread";

/// What `synchronized-on-type` reads.
#[must_use]
pub fn synchronized_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

/// Reports a `synchronized` statement whose lock has one of `types`.
pub fn synchronized_on_type(types: BTreeSet<String>) -> TypedFind {
    Box::new(move |root, facts| {
        visits(root, &|kind| kind == STATEMENT)
            .into_iter()
            .filter(|visit| {
                visit
                    .node
                    .children
                    .first()
                    .is_some_and(|c| c.kind == SYNCHRONIZED)
                    && visit
                    .node
                    .children
                    .iter()
                    .filter(|c| c.kind == EXPRESSION)
                    .any(|lock| {
                        facts
                            .type_of(&lock.span)
                            .is_some_and(|t| t.array_depth == 0 && types.contains(&t.name))
                    })
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// What `reference-equality` reads.
#[must_use]
pub fn equality_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION, "lambdaExpression", METHOD],
        &[
            FactKind::Type,
            FactKind::Members,
            FactKind::Shape,
            FactKind::Call,
            FactKind::Constant,
            FactKind::Overrides,
        ],
    )
}

/// Reports `a == b` and `a != b` when both operands have a listed type; `*` stands for any
/// reference type except classes, enums and threads, and nothing is reported inside `equals`.
/// With `*`, a comparison that identity is the right question for is not reported either.
pub fn reference_equality(types: BTreeSet<String>) -> TypedFind {
    let stream = Builtin::new("^(?:java\\.lang\\.)?System\\.(?:in|out|err)$");
    Box::new(move |root, facts| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                let parts = &visit.node.children;
                parts.len() == OPERANDS
                    && matches!(parts[1].kind.as_str(), "'=='" | "'!='")
                    && !in_equals(visit)
                    && listed(&types, &stream, &parts[0], facts)
                    && listed(&types, &stream, &parts[RIGHT], facts)
                    && !(types.contains(ANY) && identity_is_enough(root, visit, facts))
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// Whether `==` says what the code means here.
fn identity_is_enough(root: &SyntaxNode, visit: &Visit, facts: &UnitTypeFacts) -> bool {
    let [left, _, right] = visit.node.children.as_slice() else {
        return false;
    };
    let either = |known: fn(&SyntaxNode, &UnitTypeFacts) -> bool| known(left, facts) || known(right, facts);
    either(equals_is_unknown)
        || either(equals_is_identity)
        || identity_is_meant(root, visit, facts)
        || only_when_null(visit)
        || shortcut_before_content(visit, facts)
}

fn in_equals(visit: &Visit) -> bool {
    visit.ancestors.iter().any(|node| {
        node.kind == METHOD
            && node
                .children
                .iter()
                .any(|part| part.kind == IDENTIFIER && text(part) == EQUALS)
    })
}

fn listed(
    types: &BTreeSet<String>,
    stream: &Builtin,
    operand: &SyntaxNode,
    facts: &UnitTypeFacts,
) -> bool {
    let Some(ty) = facts.type_of(&operand.span) else {
        return false;
    };
    if ty.array_depth != 0 || ty.primitive {
        return false;
    }
    if types.contains(ANY) {
        any_reference(stream, operand, ty, facts)
    } else {
        types.contains(&ty.name)
    }
}

fn any_reference(
    stream: &Builtin,
    operand: &SyntaxNode,
    ty: &TypeRef,
    facts: &UnitTypeFacts,
) -> bool {
    ty.name != CLASS
        && ty.name != THREAD
        && !stream.is_whole_match(&text(operand))
        && facts.members_of(&operand.span).is_some_and(|members| {
            !members
                .ancestors
                .iter()
                .any(|a| a.name == ENUM || a.name == THREAD)
        })
}
