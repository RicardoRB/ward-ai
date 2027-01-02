//! Whether the code that follows an identity shortcut compares the same operands by content.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::dominance::{member_start, written_targets};
use crate::domain::checks::equality::identity_operands::constant_or_fixed;
use crate::domain::checks::equality::identity_shortcut::{every_node, uncast};
use crate::domain::checks::jnodes::{flat, kid, name};
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
const COMPARISONS: [&str; 6] = ["==", "!=", "<", ">", "<=", ">="];
const DECIDES: [&str; 3] = ["boolean", "int", "java.lang.Boolean"];
const BY_CONTENT: [&str; 2] = ["equals", "compareTo"];

/// The texts that stand for each of the two operands: the operand, and the locals read from it.
type Aliases = [BTreeSet<String>; 2];

/// Whether `rest` compares the two `operands` by content before either is written.
pub(super) fn content_compared(
    visit: &Visit,
    operands: [&SyntaxNode; 2],
    rest: &[&SyntaxNode],
    types: &UnitTypeFacts,
) -> bool {
    let nodes = every_node(rest);
    let mut aliases: Aliases = operands.map(|operand| BTreeSet::from([flat(operand)]));
    let constant = operands.map(|operand| constant_or_fixed(operand, types));
    let limit = first_write(&nodes, &aliases);
    let method = enclosing_method(visit);
    nodes
        .into_iter()
        .filter(|node| node.span.start_offset() < limit)
        .any(|node| {
            declare(node, &mut aliases);
            compares(node, &aliases, &method, types) || reads_other(node, &aliases, constant)
        })
}

fn enclosing_method(visit: &Visit) -> String {
    member_start(&visit.ancestors)
        .and_then(|start| {
            visit.ancestors[start..]
                .iter()
                .find(|node| node.kind == "methodDeclaration")
        })
        .map(|method| name(method))
        .unwrap_or_default()
}

fn first_write(nodes: &[&SyntaxNode], aliases: &Aliases) -> usize {
    nodes
        .iter()
        .flat_map(|node| written_targets(node))
        .filter(|(target, _)| aliases.iter().any(|set| set.contains(&flat(target))))
        .map(|(_, offset)| offset)
        .min()
        .unwrap_or(usize::MAX)
}

/// Whether `node` or an expression under it is one of `names`.
fn reads(node: &SyntaxNode, names: &BTreeSet<String>) -> bool {
    std::iter::once(node)
        .chain(all_descendants(node))
        .any(|part| part.kind == EXPRESSION && names.contains(&flat(part)))
}

/// The name and the value of a local that `node` declares.
fn declared(node: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    match node.kind.as_str() {
        "variableDeclarator" => {
            let id = kid(node, "variableDeclaratorId")?;
            let value = kid(node, "variableInitializer").and_then(|v| kid(v, EXPRESSION))?;
            Some((name(id), value))
        }
        "localVariableDeclaration" => Some((name(node), kid(node, EXPRESSION)?)),
        _ => None,
    }
}

/// Adds a local read from one operand only to the texts that stand for it.
fn declare(node: &SyntaxNode, aliases: &mut Aliases) {
    let Some((local, value)) = declared(node) else {
        return;
    };
    match [reads(value, &aliases[0]), reads(value, &aliases[1])] {
        [true, false] => {
            aliases[0].insert(local);
        }
        [false, true] => {
            aliases[1].insert(local);
        }
        _ => {}
    }
}

/// Whether `node` compares something of one operand with something of the other.
fn compares(node: &SyntaxNode, aliases: &Aliases, method: &str, types: &UnitTypeFacts) -> bool {
    if node.kind != EXPRESSION {
        return false;
    }
    match node.children.as_slice() {
        [left, operator, right] if COMPARISONS.contains(&text(operator).as_str()) => {
            let value = |side: &SyntaxNode| types.type_of(&side.span).is_some_and(|t| t.primitive);
            value(left) && value(right) && both(&[left, right], aliases)
        }
        _ => call(node).is_some_and(|(called, parts)| {
            (both(&parts, aliases) || chained(node, aliases)) && decides(node, &called, method, types)
        }),
    }
}

/// Whether a call that `node` is made on, such as a step of a builder, takes both operands.
fn chained(node: &SyntaxNode, aliases: &Aliases) -> bool {
    let mut at = node;
    while let [receiver, dot, _] = at.children.as_slice()
        && text(dot) == "."
    {
        if call(receiver).is_some_and(|(_, parts)| both(&parts, aliases)) {
            return true;
        }
        at = receiver;
    }
    false
}

/// Whether one of `parts` reads the first operand and another one the second.
fn both(parts: &[&SyntaxNode], aliases: &Aliases) -> bool {
    parts.iter().enumerate().any(|(at, first)| {
        reads(first, &aliases[0])
            && parts
                .iter()
                .enumerate()
                .any(|(other, second)| other != at && reads(second, &aliases[1]))
    })
}

/// The name of the call `node` is, and its receiver and arguments.
fn call(node: &SyntaxNode) -> Option<(String, Vec<&SyntaxNode>)> {
    let made = node.children.iter().find(|part| part.kind == METHOD_CALL)?;
    let mut parts = call_arguments(node);
    if let [receiver, dot, _] = node.children.as_slice()
        && text(dot) == "."
    {
        parts.insert(0, receiver);
    }
    Some((name(made), parts))
}

/// Whether the call answers how its parts compare: by its return type, by its name when it does
/// not resolve, or as an overload of the enclosing method that the comparison is handed to.
fn decides(node: &SyntaxNode, called: &str, method: &str, types: &UnitTypeFacts) -> bool {
    let Some(target) = types.call_target(&node.span) else {
        return BY_CONTENT.contains(&called);
    };
    let answers = |ty: &TypeRef| ty.array_depth == 0 && DECIDES.contains(&ty.name.as_str());
    target.return_type.as_ref().is_some_and(answers) || target.name == method
}

/// Whether, with one operand a constant, `node` reads what the other holds: a call on it, or a
/// `switch` over it.
fn reads_other(node: &SyntaxNode, aliases: &Aliases, constant: [bool; 2]) -> bool {
    let subject = match node.kind.as_str() {
        "switchExpression" => kid(node, EXPRESSION),
        EXPRESSION => match node.children.as_slice() {
            [receiver, dot, made] if text(dot) == "." && made.kind == METHOD_CALL => Some(receiver),
            _ => None,
        },
        _ => None,
    };
    subject.is_some_and(|subject| {
        let read = uncast(subject);
        (constant[0] && reads(read, &aliases[1])) || (constant[1] && reads(read, &aliases[0]))
    })
}
