//! Checks of `instanceof` tests and casts by the types of the tested expression: a test that only
//! asks whether the value is not null, a nested test of a disjoint class and a cast that cannot
//! match the test above it. A type the facts do not give, or whose supertypes they do not list,
//! is never reported.
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use crate::domain::checks::type_compat::{castable, expressions};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, TypeComponent, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const TYPE_TYPE: &str = "typeType";
const INSTANCEOF: &str = "'instanceof'";
const IF: &str = "'if'";
const AND: &str = "'&&'";
const OPEN: &str = "'('";
const CLOSE: &str = "')'";
const NOT_ASSIGNMENTS: [&str; 4] = ["'=='", "'!='", "'<='", "'>='"];
const IF_BRANCH: usize = 4;
const CONDITION: usize = 2;

/// What the `instanceof` and cast checks read.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION, TYPE_TYPE],
        &[FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

/// The expression inside any parentheses around `node`.
fn unwrapped(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [open, inner, close] if open.kind == OPEN && close.kind == CLOSE && inner.kind == EXPRESSION => {
            unwrapped(inner)
        }
        _ => node,
    }
}

/// The operand and the tested type of `operand instanceof Type`.
fn instance_test(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    match node.children.as_slice() {
        [operand, test, tested] if node.kind == EXPRESSION && test.kind == INSTANCEOF && tested.kind == TYPE_TYPE => {
            Some((operand, tested))
        }
        _ => None,
    }
}

/// The parts of a condition joined by `&&`, parentheses removed.
fn conjuncts(condition: &SyntaxNode) -> Vec<&SyntaxNode> {
    let node = unwrapped(condition);
    match node.children.as_slice() {
        [left, and, right] if and.kind == AND => {
            conjuncts(left).into_iter().chain(conjuncts(right)).collect()
        }
        _ => vec![node],
    }
}

/// The type, shape and members of a node, as one component; a class only, no array or primitive.
fn component(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<TypeComponent> {
    let ty = types.type_of(&node.span).filter(|t| !t.primitive && t.array_depth == 0)?;
    Some(TypeComponent {
        ty: Some(ty.clone()),
        shape: types.shape_of(&node.span).cloned(),
        members: types.members_of(&node.span).cloned(),
    })
}

/// Whether no value can be of both types, going by complete facts of both.
fn disjoint(left: &TypeComponent, right: &TypeComponent) -> bool {
    left.known() && right.known() && !castable(left, right)
}

/// The finder of `bad-instanceof`: a test of a type the operand already has.
pub fn bad_instanceof() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|node| {
                instance_test(node).is_some_and(|(operand, tested)| always_instance(operand, tested, types))
            })
            .map(|node| node.span)
            .collect()
    })
}

fn always_instance(operand: &SyntaxNode, tested: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(have), Some(want), Some(members)) = (
        component(operand, types).and_then(|c| c.ty),
        component(tested, types).and_then(|c| c.ty),
        types.members_of(&operand.span),
    ) else {
        return false;
    };
    have.name == want.name || members.ancestors.iter().any(|a| a.name == want.name)
}

/// An `if` whose condition has an `instanceof` of a plain name, and the branch it guards.
struct Guard<'a> {
    operand: String,
    tested: &'a SyntaxNode,
    branch: &'a SyntaxNode,
}

fn plain_name(written: &str) -> bool {
    !written.is_empty() && written.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')
}

fn if_parts(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    (node.kind == STATEMENT && node.children.first().is_some_and(|c| c.kind == IF))
        .then(|| (node.children.get(CONDITION), node.children.get(IF_BRANCH)))
        .and_then(|(condition, branch)| Some((condition?, branch?)))
}

fn guards(root: &SyntaxNode) -> Vec<Guard<'_>> {
    visits(root, &|kind| kind == STATEMENT)
        .iter()
        .filter_map(|visit| if_parts(visit.node))
        .flat_map(|(condition, branch)| {
            conjuncts(condition).into_iter().filter_map(move |part| {
                let (operand, tested) = instance_test(part)?;
                let operand = text(unwrapped(operand));
                plain_name(&operand).then_some(Guard { operand, tested, branch })
            })
        })
        .collect()
}

/// Whether the branch assigns the name, which could change what the test established.
fn reassigns(branch: &SyntaxNode, name: &str) -> bool {
    all_descendants(branch).into_iter().any(|node| {
        node.kind == EXPRESSION
            && matches!(node.children.as_slice(), [target, op, _]
                if op.kind.ends_with("='") && !NOT_ASSIGNMENTS.contains(&op.kind.as_str()) && text(target) == name)
    })
}

/// The finder of `nested-instance-of-conditions`: inside the branch that tests `x instanceof A`,
/// an `if` that tests `x instanceof B` with a class that no value shares with `A`.
pub fn nested_instance_of() -> TypedFind {
    Box::new(|root, types| {
        let mut found = Vec::new();
        for guard in guards(root) {
            let Some(outer) = component(guard.tested, types) else { continue };
            if reassigns(guard.branch, &guard.operand) {
                continue;
            }
            for inner in all_descendants(guard.branch).into_iter().filter_map(if_parts) {
                found.extend(conjuncts(inner.0).into_iter().filter(|part| {
                    instance_test(part).is_some_and(|(operand, tested)| {
                        text(unwrapped(operand)) == guard.operand
                            && component(tested, types).is_some_and(|other| disjoint(&outer, &other))
                    })
                }).map(|part| part.span));
            }
        }
        found
    })
}

/// The finder of `instance-of-and-cast-match-wrong-type`: inside the branch that tests
/// `x instanceof A`, a cast of `x` to a class that no value shares with `A`.
pub fn cast_wrong_type() -> TypedFind {
    Box::new(|root, types| {
        let mut seen = BTreeSet::new();
        let mut found: Vec<Span> = Vec::new();
        for guard in guards(root) {
            let Some(tested) = component(guard.tested, types) else { continue };
            if reassigns(guard.branch, &guard.operand) {
                continue;
            }
            for cast in all_descendants(guard.branch) {
                if let [open, ty, _, operand] = cast.children.as_slice()
                    && cast.kind == EXPRESSION
                    && open.kind == OPEN
                    && ty.kind == TYPE_TYPE
                    && text(unwrapped(operand)) == guard.operand
                    && component(ty, types).is_some_and(|to| disjoint(&tested, &to))
                    && seen.insert(cast.span)
                {
                    found.push(cast.span);
                }
            }
        }
        found
    })
}
