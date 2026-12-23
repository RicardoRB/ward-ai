//! `a.equals(b)` where the code around the call has tested with `instanceof` that the operands
//! are strings, so the comparison is by value although their declared types do not say so.
use super::call_match::call_arguments;
use super::jnodes::{kid, kids};
use super::support::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

const STRING: &str = "java.lang.String";
const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const TYPE_TYPE: &str = "typeType";
const MEMBERS: [&str; 2] = ["classBodyDeclaration", "interfaceBodyDeclaration"];
const WRITES: [&str; 12] = [
    "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
];
const STEPS: [&str; 2] = ["++", "--"];
const LEAVES: [&str; 4] = ["return", "throw", "continue", "break"];

/// Whether `visit` is `a.equals(b)` with a receiver a test has narrowed to `String`, and an
/// argument that is a `String` by its type or by such a test.
pub(super) fn compared_as_strings(
    visit: &Visit,
    target: &CallTarget,
    types: &UnitTypeFacts,
) -> bool {
    let call = visit.node;
    if target.name != "equals" {
        return false;
    }
    let arguments = call_arguments(call);
    let (Some(receiver), [argument]) = (call.children.first(), arguments.as_slice()) else {
        return false;
    };
    let narrowed = |operand: &SyntaxNode| {
        variable(operand).is_some_and(|name| narrowed(&visit.ancestors, call, &name, types))
    };
    let is_string = types
        .type_of(&argument.span)
        .is_some_and(|ty| ty.name == STRING && ty.array_depth == 0);
    narrowed(receiver) && (is_string || narrowed(argument))
}

/// The name a lone variable reads.
fn variable(expression: &SyntaxNode) -> Option<String> {
    let primary = match expression.children.as_slice() {
        [only] if expression.kind == EXPRESSION => only,
        _ => return None,
    };
    match primary.children.as_slice() {
        [name] if name.kind == "identifier" => Some(text(name)),
        _ => None,
    }
}

/// Whether a test that dominates `call` in its member found `name` to be a `String`, and the
/// member never writes the name.
fn narrowed(
    ancestors: &[&SyntaxNode],
    call: &SyntaxNode,
    name: &str,
    types: &UnitTypeFacts,
) -> bool {
    let start = ancestors
        .iter()
        .rposition(|node| MEMBERS.contains(&node.kind.as_str()));
    let Some(start) = start else {
        return false;
    };
    let path = &ancestors[start..];
    let children = path.iter().skip(1).copied().chain([call]);
    !written(path[0], name)
        && path
            .iter()
            .zip(children)
            .any(|(parent, child)| guarded(parent, child, name, types))
}

fn written(member: &SyntaxNode, name: &str) -> bool {
    let is_name = |node: &SyntaxNode| variable(node).is_some_and(|n| n == name);
    all_descendants(member)
        .into_iter()
        .filter(|node| node.kind == EXPRESSION)
        .any(|node| match node.children.as_slice() {
            [left, operator, _] => WRITES.contains(&text(operator).as_str()) && is_name(left),
            [one, two] => {
                (STEPS.contains(&text(one).as_str()) && is_name(two))
                    || (STEPS.contains(&text(two).as_str()) && is_name(one))
            }
            _ => false,
        })
}

/// Whether `parent` reaches `child` only when `name` is a `String`.
fn guarded(parent: &SyntaxNode, child: &SyntaxNode, name: &str, types: &UnitTypeFacts) -> bool {
    let known = |condition: &SyntaxNode, truth: bool| implies(condition, truth, name, types);
    let is = |node: &SyntaxNode| node.span == child.span && node.kind == child.kind;
    if parent.kind == "block" {
        return parent
            .children
            .iter()
            .take_while(|statement| !is(statement))
            .filter_map(|statement| kid(statement, STATEMENT))
            .any(|statement| {
                early_exit(statement).is_some_and(|condition| known(condition, false))
            });
    }
    let parts = &parent.children;
    let token = |i: usize| parts.get(i).map(text).unwrap_or_default();
    if parent.kind == STATEMENT && token(0) == "if" {
        return parts.get(2).is_some_and(|condition| {
            (parts.get(4).is_some_and(is) && known(condition, true))
                || (parts.get(6).is_some_and(is) && known(condition, false))
        });
    }
    match parts.as_slice() {
        [left, operator, right] if is(right) => match text(operator).as_str() {
            "&&" => known(left, true),
            "||" => known(left, false),
            _ => false,
        },
        [condition, question, yes, _, no] if text(question) == "?" => {
            (is(yes) && known(condition, true)) || (is(no) && known(condition, false))
        }
        _ => false,
    }
}

/// The condition of an `if` whose first branch always leaves.
fn early_exit(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let parts = &statement.children;
    (parts.first().is_some_and(|first| text(first) == "if") && parts.get(4).is_some_and(leaves))
        .then(|| parts.get(2))
        .flatten()
}

fn leaves(statement: &SyntaxNode) -> bool {
    let Some(first) = statement.children.first() else {
        return false;
    };
    if first.kind == "block" {
        return kids(first, "blockStatement")
            .last()
            .and_then(|last| kid(last, STATEMENT))
            .is_some_and(leaves);
    }
    LEAVES.contains(&text(first).as_str())
}

/// Whether `condition` having the value `truth` means that `name` is a `String`.
fn implies(condition: &SyntaxNode, truth: bool, name: &str, types: &UnitTypeFacts) -> bool {
    let next = |inner: &SyntaxNode, value: bool| implies(inner, value, name, types);
    match condition.children.as_slice() {
        [primary] => match primary.children.as_slice() {
            [open, inner, _] if text(open) == "(" => next(inner, truth),
            _ => false,
        },
        [not, inner] if text(not) == "!" => next(inner, !truth),
        [left, operator, right] => match text(operator).as_str() {
            "&&" if truth => next(left, true) || next(right, true),
            "||" if !truth => next(left, false) || next(right, false),
            "instanceof" => {
                truth && variable(left).is_some_and(|n| n == name) && is_string(right, types)
            }
            _ => false,
        },
        _ => false,
    }
}

fn is_string(tested: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let written = if tested.kind == TYPE_TYPE {
        Some(tested)
    } else {
        all_descendants(tested)
            .into_iter()
            .find(|node| node.kind == TYPE_TYPE)
    };
    written
        .and_then(|node| types.type_of(&node.span))
        .is_some_and(|ty| ty.name == STRING && ty.array_depth == 0)
}
