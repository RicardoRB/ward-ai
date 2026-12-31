//! The exemptions that read the declarations around a match.

use crate::domain::syntax::{child, children, is_assignment, name_text, text};
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingKind, UnitScopes};
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The kinds of node whose code runs each time it is called or gone round.
const REPEATED: [&str; 6] = ["lambda_expression", "anonymous_method_expression", "local_function_declaration", "query_expression", "iteration_statement", "accessor_declaration"];

/// The innermost `member_declaration` of `path`, with its place.
fn member<'a>(path: &[&'a SyntaxNode]) -> Option<(usize, &'a SyntaxNode)> {
    path.iter().copied().enumerate().rev().find(|(_, node)| node.kind == "member_declaration")
}

/// `P => value`, which is read each time.
fn is_expression_body(node: &SyntaxNode) -> bool {
    node.kind == "property_body" && node.children.first().is_some_and(|arrow| text(arrow).starts_with("=>"))
}

fn is_static(member: &SyntaxNode) -> bool {
    children(member, "modifier").any(|modifier| text(modifier) == "static")
}

fn body_of(member: &SyntaxNode) -> Option<&SyntaxNode> {
    child(member, "member_body")?.children.first()
}

/// Whether the match is in the initializer of a static field or property, or in a static
/// constructor, and in nothing there that runs again.
pub(super) fn runs_once(path: &[&SyntaxNode]) -> bool {
    let Some((at, member)) = member(path) else { return false };
    let once = body_of(member).is_some_and(|body| matches!(body.kind.as_str(), "field_declaration" | "property_declaration" | "constructor_declaration"));
    once && is_static(member) && !path[at..].iter().any(|node| REPEATED.contains(&node.kind.as_str()) || is_expression_body(node))
}

/// Whether a method that the `Dispose` override at the end of `path` calls, directly or through
/// further methods of the class, calls `base.Dispose`.
pub(super) fn base_disposed_in_helper(path: &[&SyntaxNode]) -> bool {
    let Some((at, dispose)) = member(path) else { return false };
    let Some(class) = at.checked_sub(1).and_then(|above| path.get(above)) else { return false };
    let methods: Vec<&SyntaxNode> = children(class, "member_declaration").filter_map(body_of).filter(|body| body.kind == "method_declaration").collect();
    let mut seen = BTreeSet::new();
    let mut pending: Vec<&SyntaxNode> = vec![dispose];
    while let Some(body) = pending.pop() {
        for (name, arity) in own_calls(body) {
            for method in methods.iter().filter(|method| signature(method) == (name.clone(), arity)) {
                if disposes_base(method) {
                    return true;
                }
                if seen.insert((name.clone(), arity)) {
                    pending.push(method);
                }
            }
        }
    }
    false
}

/// The name and the number of parameters of a method.
fn signature(method: &SyntaxNode) -> (String, usize) {
    let name = child(method, "member_name").map(name_text).unwrap_or_default();
    (name, child(method, "parameter_list").map_or(0, |list| children(list, "parameter").count()))
}

/// The calls `Name(…)` and `this.Name(…)` under `node`, each with its number of arguments.
fn own_calls(node: &SyntaxNode) -> Vec<(String, usize)> {
    let mut found: Vec<(String, usize)> = node.children.iter().flat_map(own_calls).collect();
    let [callee, rest @ ..] = node.children.as_slice() else { return found };
    if node.kind != "primary_expression" || rest.first().is_none_or(|open| text(open) != "(") {
        return found;
    }
    let written = text(callee);
    let name = written.strip_prefix("this.").unwrap_or(&written);
    if name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        let arguments = rest.iter().find(|list| list.kind == "argument_list").map_or(0, |list| children(list, "argument").count());
        found.push((name.to_owned(), arguments));
    }
    found
}

fn disposes_base(node: &SyntaxNode) -> bool {
    (node.kind == "base_access" && node.children.iter().any(|child| text(child) == "Dispose")) || node.children.iter().any(disposes_base)
}

/// Where each use of a constant of the file starts.
pub(super) fn constants(scopes: &UnitScopes) -> HashSet<usize> {
    scopes.references().iter().filter(|one| one.resolved.as_ref().is_some_and(|binding| binding.kind == BindingKind::Constant)).map(|one| one.span.start_offset()).collect()
}

/// Whether the SQL text that the match builds is all a sum of string literals and constants.
pub(super) fn constant_text(path: &[&SyntaxNode], constants: &HashSet<usize>) -> bool {
    let Some(mut sum) = path.iter().rev().find_map(|node| sql_text(node)) else { return false };
    while let [only] = sum.children.as_slice() {
        sum = only;
    }
    is_sum(sum) && all_constant(sum, constants) && !member(path).is_some_and(|(_, member)| appends_variable(member, constants))
}

/// Whether each operand of a text is a string literal or a constant.
fn all_constant(value: &SyntaxNode, constants: &HashSet<usize>) -> bool {
    operands(value).into_iter().all(|operand| operand.kind.ends_with("String_Literal") || operand.kind == "Simple_Identifier" && constants.contains(&operand.span.start_offset()))
}

/// Whether `node` adds something else than constant text to a command that already has a text:
/// `command.CommandText += id` or `command.CommandText = command.CommandText + id`.
fn appends_variable(node: &SyntaxNode, constants: &HashSet<usize>) -> bool {
    let appended = is_assignment(node) && appended_text(node).is_some_and(|value| !all_constant(value, constants));
    appended || node.children.iter().any(|child| appends_variable(child, constants))
}

fn appended_text(assignment: &SyntaxNode) -> Option<&SyntaxNode> {
    let (target, value) = (assignment.children.first()?, assignment.children.last()?);
    let grows = assignment.children.get(1).is_some_and(|operator| text(operator) == "+=") || text(value).contains("CommandText");
    (grows && text(target).ends_with("CommandText")).then_some(value)
}

/// The text of the command: the first argument of `new …Command(…)`, or what `CommandText` is given.
fn sql_text(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if is_assignment(node) {
        return node.children.last();
    }
    let arguments = child(node, "argument_list").filter(|_| node.kind == "object_creation_expression")?;
    child(child(arguments, "argument")?, "argument_value")
}

fn is_sum(node: &SyntaxNode) -> bool {
    matches!(node.children.as_slice(), [_, plus, _] if text(plus) == "+")
}

/// The operands of a chain of `+`, each without the wrappers around it.
fn operands(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    match node.children.as_slice() {
        [only] => operands(only),
        [left, _, right] if is_sum(node) => operands(left).into_iter().chain(operands(right)).collect(),
        _ => vec![node],
    }
}

/// The class the match declares or is declared in.
fn class_in(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "class_declaration" {
        return Some(node);
    }
    node.children.iter().filter(|child| child.kind != "class_body").find_map(class_in)
}

pub(super) fn derived(path: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    let class = path.last().and_then(|found| class_in(found));
    class.and_then(|class| types.reach_of(&class.span)).is_some_and(|reach| reach.instances.derived)
}

pub(super) fn in_attribute_class(path: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    let class = path.iter().rev().find(|node| node.kind == "class_declaration");
    class.and_then(|class| types.members_of(&class.span)).is_some_and(|members| members.ancestors.iter().any(|ancestor| ancestor.name == "System.Attribute"))
}
