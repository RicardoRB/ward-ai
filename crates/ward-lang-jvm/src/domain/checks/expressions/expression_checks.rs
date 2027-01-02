//! Checks of single expressions by operand types: `computeIfAbsent` with an ambiguous
//! constructor reference, an argument cast that a call undoes, a conditional that coerces its
//! branches, and an assignment to a pattern variable.
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::jsyntax::{assignment_target, is_assignment};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, TypedFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeMembers, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

fn expressions(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == EXPRESSION)
        .iter()
        .map(|visit| visit.node)
        .collect()
}

/// What `compute-if-absent-reference` reads.
#[must_use]
pub fn compute_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION, "typeType"],
        &[FactKind::Call, FactKind::Type, FactKind::Members],
    )
}

/// `map.computeIfAbsent(key, T::new)` where `T` has a no-argument and a one-argument constructor.
pub fn compute_if_absent_reference() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| is_compute_if_absent(call, types))
            .filter_map(|call| {
                let arguments = call_arguments(call);
                let [key, value] = arguments.as_slice() else {
                    return None;
                };
                (!plain_name(key) && ambiguous(value, types)).then_some(value.span)
            })
            .collect()
    })
}

fn is_compute_if_absent(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .call_target(&call.span)
        .is_some_and(|t| t.name == "computeIfAbsent" && t.parameters.len() == 2)
        && call
        .children
        .first()
        .is_some_and(|receiver| receiver.kind == EXPRESSION && is_map(receiver, types))
}

fn is_map(receiver: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&receiver.span)
        .is_some_and(|ty| ty.name == "java.util.Map")
        || types
        .members_of(&receiver.span)
        .is_some_and(|m| m.ancestors.iter().any(|a| a.name == "java.util.Map"))
}

fn plain_name(key: &SyntaxNode) -> bool {
    let written = text(key);
    !written.is_empty()
        && written
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

fn ambiguous(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [ty, colons, new] = argument.children.as_slice() else {
        return false;
    };
    ty.kind == "typeType"
        && colons.kind == "'::'"
        && new.kind == "'new'"
        && types
            .members_of(&ty.span)
            .is_some_and(|m| constructors(m, 0) == 1 && constructors(m, 1) > 0)
}

fn constructors(members: &TypeMembers, parameters: usize) -> usize {
    members
        .methods
        .iter()
        .filter(|m| m.name == "<init>" && m.parameters.len() == parameters)
        .count()
}

/// What `casted-argument` and `ternary-coercion` read.
#[must_use]
pub fn type_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

/// What a `casted-argument` rule names.
pub struct Cast {
    /// The receiver text, such as `Math`.
    pub receiver: String,
    /// The method name.
    pub method: String,
    /// The cast type text.
    pub cast: String,
    /// The operand types the cast gives up.
    pub operand_types: BTreeSet<String>,
}

/// `receiver.method((cast) operand)` where the operand has one of the listed types.
pub fn casted_argument(rule: Cast) -> TypedFind {
    Box::new(move |root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| casts_argument(call, &rule, types))
            .map(|call| call.span)
            .collect()
    })
}

fn casts_argument(call: &SyntaxNode, rule: &Cast, types: &UnitTypeFacts) -> bool {
    let Some(invoked) = call.children.iter().find(|p| p.kind == "methodCall") else {
        return false;
    };
    if call.children.first().map(text).as_deref() != Some(rule.receiver.as_str()) {
        return false;
    }
    let named = invoked
        .children
        .iter()
        .any(|c| c.kind == "identifier" && text(c) == rule.method);
    named && only_argument(invoked).is_some_and(|argument| cast_operand(argument, rule, types))
}

fn only_argument(invoked: &SyntaxNode) -> Option<&SyntaxNode> {
    let arguments = crate::domain::checks::finder_checks::all_descendants(invoked)
        .into_iter()
        .find(|node| node.kind == "expressionList")
        .map(|list| list.children.iter().filter(|c| c.kind == EXPRESSION).collect())
        .unwrap_or_else(Vec::new);
    match arguments.as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

fn cast_operand(argument: &SyntaxNode, rule: &Cast, types: &UnitTypeFacts) -> bool {
    let [_, ty, _, operand] = argument.children.as_slice() else {
        return false;
    };
    ty.kind == "typeType"
        && text(ty) == rule.cast
        && types
            .type_of(&operand.span)
            .is_some_and(|given| given.array_depth == 0 && rule.operand_types.contains(&given.name))
}

const BOXES: [(&str, &str); 7] = [
    ("java.lang.Byte", "byte"),
    ("java.lang.Short", "short"),
    ("java.lang.Character", "char"),
    ("java.lang.Integer", "int"),
    ("java.lang.Long", "long"),
    ("java.lang.Float", "float"),
    ("java.lang.Double", "double"),
];

/// A conditional whose branches are different numeric types, one of them boxed.
pub fn ternary_coercion() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|node| {
                let [_, question, when_true, _, when_false] = node.children.as_slice() else {
                    return false;
                };
                question.kind == "'?'" && coerces(when_true, when_false, types)
            })
            .map(|node| node.span)
            .collect()
    })
}

fn coerces(when_true: &SyntaxNode, when_false: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let branch = |node: &SyntaxNode| types.type_of(&node.span).filter(|t| t.array_depth == 0);
    let (Some(first), Some(second)) = (branch(when_true), branch(when_false)) else {
        return false;
    };
    let (a, b) = (numeric(first), numeric(second));
    a.is_some() && b.is_some() && a != b && (boxed(first) || boxed(second))
}

fn boxed(ty: &TypeRef) -> bool {
    BOXES.iter().any(|(boxed, _)| *boxed == ty.name)
}

fn numeric(ty: &TypeRef) -> Option<&'static str> {
    BOXES
        .iter()
        .find(|(boxed, primitive)| *boxed == ty.name || (ty.primitive && *primitive == ty.name))
        .map(|(_, primitive)| *primitive)
}

/// The finder of the `pattern-variable-assignment` check: `{value}` is the variable.
pub fn pattern_variable_assignment() -> FindBoxed {
    Box::new(|root, _| {
        let mut variables: Vec<(String, &SyntaxNode)> = Vec::new();
        let mut assignments = Vec::new();
        for visit in visits(root, &|kind| kind == EXPRESSION) {
            let Some(callable) = visit
                .ancestors
                .iter()
                .rev()
                .find(|a| matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration"))
            else {
                continue;
            };
            for pair in visit.node.children.windows(2) {
                if pair[0].kind == "'instanceof'" && pair[1].kind == "typeType" {
                    variables.extend(pattern_name(&pair[1]).map(|name| (name, *callable)));
                }
            }
            if is_assignment(visit.node) {
                assignments.push((visit.node, *callable));
            }
        }
        assignments
            .into_iter()
            .filter_map(|(assignment, callable)| {
                let target = assignment_target(assignment);
                (is_name(&target)
                    && variables
                    .iter()
                    .any(|(name, owner)| *name == target && owner.span == callable.span))
                    .then(|| Hit::with(assignment.children[1].span, target))
            })
            .collect()
    })
}

fn is_name(written: &str) -> bool {
    let mut chars = written.chars();
    chars
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_' || first == '$')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

fn pattern_name(ty: &SyntaxNode) -> Option<String> {
    let all = leaves(ty);
    let [.., before, last] = all.as_slice() else {
        return None;
    };
    (is_name(leaf_text(last)) && leaf_text(before) != ".").then(|| leaf_text(last).to_owned())
}

/// Types whose zero-argument `read()` gives the next unit as an `int`, with -1 at the end.
const SINGLE_READ_TYPES: [&str; 9] = [
    "java.io.InputStream",
    "java.io.FileInputStream",
    "java.io.BufferedInputStream",
    "java.io.DataInputStream",
    "java.io.Reader",
    "java.io.BufferedReader",
    "java.io.InputStreamReader",
    "java.io.FileReader",
    "java.io.PushbackReader",
];

/// A `(byte)` or `(char)` cast applied straight to a single-unit `read()` call, which hides -1.
pub fn narrowed_read() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|cast| narrows_read(cast, types))
            .map(|cast| cast.span)
            .collect()
    })
}

fn narrows_read(cast: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [open, ty, _, operand] = cast.children.as_slice() else {
        return false;
    };
    open.kind == "'('"
        && ty.kind == "typeType"
        && matches!(text(ty).as_str(), "byte" | "char")
        && types.call_target(&unparenthesized(operand).span).is_some_and(|target| {
            target.name == "read"
                && target.parameters.is_empty()
                && target
                    .declaring_type
                    .as_ref()
                    .is_some_and(|owner| SINGLE_READ_TYPES.contains(&owner.name.as_str()))
        })
}

/// The expression inside any number of redundant parentheses.
fn unparenthesized(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [only] => unparenthesized(only),
        [open, inner, close] if open.kind == "'('" && close.kind == "')'" => unparenthesized(inner),
        _ => node,
    }
}
