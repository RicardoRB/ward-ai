//! `ordinal()` used for what it is meant for: the place of a constant in an array or in a bit
//! mask. The value is the shift distance or the array index, also after `/` or `%` and through
//! parentheses, or a local variable that only serves as one of the two or is compared with the
//! length of an array.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
const PRIMARY: &str = "primary";
const DECLARATION: &str = "localVariableDeclaration";
const ENUM: &str = "java.lang.Enum";
const SHIFT_ASSIGNMENTS: [&str; 3] = ["<<=", ">>=", ">>>="];
const COMPARISONS: [&str; 6] = ["<", "<=", ">", ">=", "==", "!="];

/// Whether `call` is `Enum.ordinal()` and its value only says where something is.
pub(crate) fn positional(visit: &Visit, target: &CallTarget, types: &UnitTypeFacts) -> bool {
    target.name == "ordinal"
        && target
            .declaring_type
            .as_ref()
            .is_some_and(|owner| owner.name == ENUM)
            && placed(&visit.ancestors, visit.node, types)
}

fn placed(ancestors: &[&SyntaxNode], value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (above, value) = widened(ancestors, value);
    above.last().is_some_and(|parent| {
        is_position(parent, value) || (holds_local(parent) && local_places(above, types))
    })
}

/// The outermost expression that still is the value of `value` in parentheses, or a quotient or
/// remainder of it, with the ancestors above that expression.
fn widened<'a, 'n>(
    mut ancestors: &'a [&'n SyntaxNode],
    mut value: &'n SyntaxNode,
) -> (&'a [&'n SyntaxNode], &'n SyntaxNode) {
    while let Some((parent, above)) = ancestors.split_last() {
        let same = is_parentheses(parent)
            || (parent.kind == EXPRESSION && wraps_primary(parent, value))
            || divides(parent, value);
        if !same {
            break;
        }
        (ancestors, value) = (above, *parent);
    }
    (ancestors, value)
}

fn is_parentheses(node: &SyntaxNode) -> bool {
    node.kind == PRIMARY && node.children.first().is_some_and(|c| text(c) == "(")
}

fn wraps_primary(parent: &SyntaxNode, value: &SyntaxNode) -> bool {
    matches!(parent.children.as_slice(), [only] if only.span == value.span && value.kind == PRIMARY)
}

fn divides(parent: &SyntaxNode, value: &SyntaxNode) -> bool {
    matches!(parent.children.as_slice(), [left, operator, _]
        if left.span == value.span && matches!(text(operator).as_str(), "/" | "%"))
}

/// Whether `value` is the index or the shift distance of `parent`.
fn is_position(parent: &SyntaxNode, value: &SyntaxNode) -> bool {
    let at = |node: Option<&SyntaxNode>| node.is_some_and(|n| n.span == value.span);
    let parts = &parent.children;
    let token = |i: usize| parts.get(i).map(text).unwrap_or_default();
    let index = token(1) == "[" && at(parts.get(2));
    let angle = |node: &SyntaxNode| matches!(text(node).as_str(), "<" | ">");
    let shift = matches!(parts.as_slice(), [_, first, second, .., last] if angle(first) && angle(second) && at(Some(last)));
    let assigned = SHIFT_ASSIGNMENTS.contains(&token(1).as_str()) && at(parts.get(2));
    parent.kind == EXPRESSION && (index || shift || assigned)
}

/// Whether `parent` gives a local variable its value.
fn holds_local(parent: &SyntaxNode) -> bool {
    matches!(parent.kind.as_str(), "variableInitializer" | DECLARATION)
}

/// Whether every use of the local declared around `ancestors` is a place, or a comparison with
/// the length of an array.
fn local_places(ancestors: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    let Some(at) = ancestors.iter().rposition(|node| node.kind == DECLARATION) else {
        return false;
    };
    let block = ancestors[..at]
        .iter()
        .rev()
        .find(|node| node.kind == "block");
    let name = declared_name(ancestors[at], ancestors.last().copied());
    let (Some(block), Some(name)) = (block, name) else {
        return false;
    };
    let mut uses = Vec::new();
    collect_uses(block, &name, &mut Vec::new(), &mut uses);
    !uses.is_empty()
        && uses
            .into_iter()
            .all(|(above, node)| used_as_place(&above, node, types))
}

/// The name the declaration gives the value of `initializer`.
fn declared_name(declaration: &SyntaxNode, initializer: Option<&SyntaxNode>) -> Option<String> {
    if let Some(name) = kid(declaration, "identifier") {
        return Some(text(name));
    }
    let span = initializer?.span;
    kids(declaration, "variableDeclarators")
        .into_iter()
        .flat_map(|list| kids(list, "variableDeclarator"))
        .find(|declarator| all_descendants(declarator).iter().any(|n| n.span == span))
        .and_then(|declarator| kid(declarator, "variableDeclaratorId"))
        .map(text)
}

type Use<'n> = (Vec<&'n SyntaxNode>, &'n SyntaxNode);

/// The expressions below `node` that read the name `name`, with their ancestors.
fn collect_uses<'n>(
    node: &'n SyntaxNode,
    name: &str,
    above: &mut Vec<&'n SyntaxNode>,
    found: &mut Vec<Use<'n>>,
) {
    if node.kind == PRIMARY && kid(node, "identifier").is_some_and(|id| text(id) == name) {
        found.push((above.clone(), node));
        return;
    }
    above.push(node);
    node.children
        .iter()
        .for_each(|child| collect_uses(child, name, above, found));
    above.pop();
}

/// Whether the read `node`, a `primary`, is an index, a shift distance or compared with a length.
fn used_as_place(above: &[&SyntaxNode], node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (above, value) = widened(above, node);
    above.last().is_some_and(|parent| {
        is_position(parent, value) || compared_with_length(parent, value, types)
    })
}

fn compared_with_length(parent: &SyntaxNode, value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [left, operator, right] = parent.children.as_slice() else {
        return false;
    };
    let other = if left.span == value.span { right } else { left };
    COMPARISONS.contains(&text(operator).as_str()) && is_array_length(other, types)
}

fn is_array_length(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    matches!(node.children.as_slice(), [array, dot, name]
        if text(dot) == "." && text(name) == "length"
        && types.type_of(&array.span).is_some_and(|ty| ty.array_depth > 0))
}
