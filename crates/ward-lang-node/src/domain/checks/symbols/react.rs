//! What the React checks share: which functions are components, the code a function runs itself (not
//! the functions nested in it), and the parts of a call.

use super::stability::{Imports, hook_named};
use super::tree::{declared_name, dotted_name};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const FUNCTION: &str = "functionDeclaration";
const ARROW: &str = "arrowFunctionDeclaration";
const ANONYMOUS: &str = "anonymousFunction";
const BODY: &str = "functionBody";
const ARROW_BODY: &str = "arrowFunctionBody";
const WRAPPERS: [&str; 2] = ["memo", "forwardRef"];
/// The nodes whose inside is code of another function.
const BOUNDARIES: [&str; 4] = [ANONYMOUS, FUNCTION, ARROW, BODY];

/// The functions of the file that are components: a function named with a capital letter that
/// renders (returns markup, or only `null` after calling a hook) (a declaration, or an arrow or function expression assigned to such a name), and
/// a function passed to `memo` or `forwardRef` of React.
pub(super) fn components<'t>(root: &'t SyntaxNode, imports: &Imports) -> Vec<&'t SyntaxNode> {
    functions(root)
        .into_iter()
        .filter(|(function, ancestors)| is_component(function, ancestors, imports))
        .map(|(function, _)| function)
        .collect()
}

/// The function an `anonymousFunction` node is: the TypeScript tree wraps it in a declaration, the
/// JavaScript tree puts its parts in the node itself.
pub(super) fn function_core(anonymous: &SyntaxNode) -> &SyntaxNode {
    anonymous.children.iter().find(|child| child.kind == FUNCTION || child.kind == ARROW).unwrap_or(anonymous)
}

/// Every function of the tree with the nodes above it, outside in. An arrow or function expression
/// is the node that holds its parts, and the node above it is its `anonymousFunction` when it has
/// one: the ancestors end with that node.
pub(super) fn functions(root: &SyntaxNode) -> Vec<(&SyntaxNode, Vec<&SyntaxNode>)> {
    visits(root, &|kind| kind == FUNCTION || kind == ARROW || kind == ANONYMOUS)
        .into_iter()
        .filter(|visit| visit.node.kind != ANONYMOUS || std::ptr::eq(function_core(visit.node), visit.node))
        .map(|visit| (visit.node, visit.ancestors))
        .collect()
}

fn is_component(function: &SyntaxNode, ancestors: &[&SyntaxNode], imports: &Imports) -> bool {
    let outside = match ancestors.last() {
        Some(parent) if parent.kind == ANONYMOUS => &ancestors[..ancestors.len() - 1],
        _ => ancestors,
    };
    if outside.len() == ancestors.len() && function.kind == FUNCTION {
        let named = function.children.iter().find(|c| c.kind == "identifier").is_some_and(|name| capitalised(&text(name)));
        return named && renders(function, imports);
    }
    let Some(position) = outside.len().checked_sub(2) else { return false };
    match outside[position].kind.as_str() {
        "variableDeclaration" => declared_name(outside[position]).is_some_and(|name| capitalised(&name)) && renders(function, imports),
        "argument" => wrapped_by_react(&outside[..position], imports),
        _ => false,
    }
}

/// Whether a function renders: it returns markup, or it calls a hook of React and returns only
/// `null`, as a component that only keeps state or runs effects does.
fn renders(function: &SyntaxNode, imports: &Imports) -> bool {
    returns_markup(function) || renders_nothing(function, imports)
}

fn renders_nothing(function: &SyntaxNode, imports: &Imports) -> bool {
    let (mut hooks, mut nulls, mut others) = (false, false, false);
    walk_shallow(&body_roots(function), &mut |node, _| {
        if node.kind == "returnStatement" {
            let returns_null = matches!(text(node).trim_end_matches(';'), "returnnull");
            nulls |= returns_null;
            others |= !returns_null;
        }
        let callee = call_parts(node).and_then(|(callee, _)| dotted_name(callee));
        hooks |= callee.is_some_and(|callee| hook_named(&callee, imports).is_some_and(|name| name.starts_with("use")));
    });
    hooks && nulls && !others
}

/// Whether the argument whose ancestors are given is passed to `memo` or `forwardRef` of React.
fn wrapped_by_react(ancestors: &[&SyntaxNode], imports: &Imports) -> bool {
    let call = ancestors.iter().rev().find(|node| node.kind == "singleExpression");
    let callee = call.and_then(|call| call.children.first()).and_then(dotted_name);
    callee.is_some_and(|callee| hook_named(&callee, imports).is_some_and(|name| WRAPPERS.contains(&name)))
}

fn capitalised(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase)
}

fn returns_markup(function: &SyntaxNode) -> bool {
    !visits(function, &|kind| kind == "jsxElement").is_empty()
}

/// The nodes of the body of a function, without the braces of a block.
pub(super) fn body_roots(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(body) = function.children.iter().find(|child| child.kind == BODY || child.kind == ARROW_BODY) else { return Vec::new() };
    if body.kind == BODY {
        return body.children.iter().collect();
    }
    body.children.iter().flat_map(|child| if child.kind == BODY { child.children.iter().collect() } else { vec![child] }).collect()
}

/// Calls `visit` with each node of `roots` and below, and the nodes above it from the first root
/// on, without going into a function nested in the roots: the function node itself is visited.
pub(super) fn walk_shallow<'t>(roots: &[&'t SyntaxNode], visit: &mut impl FnMut(&'t SyntaxNode, &[&'t SyntaxNode])) {
    let mut stack = Vec::new();
    for root in roots {
        descend(root, &mut stack, visit);
    }
}

fn descend<'t>(node: &'t SyntaxNode, stack: &mut Vec<&'t SyntaxNode>, visit: &mut impl FnMut(&'t SyntaxNode, &[&'t SyntaxNode])) {
    visit(node, stack);
    if BOUNDARIES.contains(&node.kind.as_str()) {
        return;
    }
    stack.push(node);
    for child in &node.children {
        descend(child, stack, visit);
    }
    stack.pop();
}

/// The first parameter of a function when it is an object pattern.
pub(super) fn props_pattern(function: &SyntaxNode) -> Option<&SyntaxNode> {
    let list = function.children.iter().find(|child| matches!(child.kind.as_str(), "callSignature" | "formalParameterList" | "arrowFunctionParameters"))?;
    let parameter = visits(list, &|kind| matches!(kind, "requiredParameter" | "formalParameterArg")).into_iter().next()?.node;
    let pattern = visits(parameter, &|kind| kind == "objectLiteral").into_iter().next()?.node;
    (pattern.span.start_offset() == parameter.span.start_offset()).then_some(pattern)
}

/// A call written `callee(arguments)`: the callee and the `arguments` node. A `new` expression is
/// not a call.
pub(super) fn call_parts(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    if node.kind != "singleExpression" {
        return None;
    }
    let [callee, arguments] = node.children.as_slice() else { return None };
    (arguments.kind == "arguments" && callee.kind == "singleExpression").then_some((callee, arguments))
}

/// The argument expressions of an `arguments` node.
pub(super) fn argument_expressions(arguments: &SyntaxNode) -> Vec<&SyntaxNode> {
    arguments
        .children
        .iter()
        .flat_map(|child| match child.kind.as_str() {
            "argumentList" => child.children.iter().collect::<Vec<_>>(),
            _ => vec![child],
        })
        .filter(|argument| argument.kind == "argument")
        .filter_map(|argument| argument.children.iter().find(|child| child.kind == "singleExpression"))
        .collect()
}

/// The object and the member name of a callee written `object.member`.
pub(super) fn member_of(callee: &SyntaxNode) -> Option<(&SyntaxNode, String)> {
    let [object, dot, member] = callee.children.as_slice() else { return None };
    matches!(dot.kind.as_str(), "'.'" | "'?.'").then(|| (object, text(member)))
}

/// The class named in a `new Name(...)` expression.
pub(super) fn constructed(node: &SyntaxNode) -> Option<String> {
    let [new, name, ..] = node.children.as_slice() else { return None };
    (new.kind == "'new'").then(|| text(name))
}
