//! Expressions whose value the code fixes whatever its operands hold.

use super::conditions::{DIGITS, MethodCall, NAME, WORD, characters, is_literal, literal_text};
use super::file::plain_name;
use super::{File, proof, site};
use crate::domain::checks::trees::{child, children, compact};
use crate::domain::flow::syntax::between;
use ward_analysis_api::domain::ir::{FlowSite, Span, SyntaxNode};

const XML_ESCAPER: &str = "CFXMLCreateStringByEscapingEntities";

/// The proofs that a postfix expression gives: a table element, an enum case, a filtered or escaped
/// text.
pub(super) fn postfix(node: &SyntaxNode, file: &File) -> Vec<FlowSite> {
    let found = element(node, file).or_else(|| enum_case(node, file)).or_else(|| filtered(node, file)).or_else(|| escaped(node, file));
    found.into_iter().collect()
}

/// `table[name]`: one of the literals of the table.
fn element(node: &SyntaxNode, file: &File) -> Option<FlowSite> {
    let [table, open, index, ..] = node.children.as_slice() else { return None };
    if open.kind != "'['" || node.children.len() != 4 {
        return None;
    }
    plain_name(index)?;
    file.is_constant_collection(table).then(|| fixed(node.span))
}

/// The arguments of a call `name(…)`, with their labels.
fn call<'a>(node: &'a SyntaxNode) -> Option<(String, Vec<&'a SyntaxNode>)> {
    let [callee, clause] = node.children.as_slice() else { return None };
    if clause.kind != "function_call_argument_clause" {
        return None;
    }
    let name = plain_name(callee)?;
    let list = child(clause, "function_call_argument_list")?;
    Some((compact(name), children(list, "function_call_argument").collect()))
}

/// A value an expression only reads: no call of it runs.
fn simple(node: &SyntaxNode) -> bool {
    !matches!(node.kind.as_str(), "function_call_argument_clause" | "trailing_closure" | "closure_expression")
        && node.children.iter().all(simple)
}

/// `Name(rawValue: value)` of an enum of strings: a case of the enum, or nothing.
fn enum_case(node: &SyntaxNode, file: &File) -> Option<FlowSite> {
    let (name, arguments) = call(node)?;
    let [argument] = arguments[..] else { return None };
    let labelled = child(argument, "label_identifier").is_some_and(|label| compact(label) == "rawValue");
    let value = child(argument, "expression")?;
    (labelled && simple(value) && file.is_string_enum(&name)).then(|| fixed(node.span))
}

/// `name.filter { $0.isNumber }`: only the characters the predicate accepts.
fn filtered(node: &SyntaxNode, file: &File) -> Option<FlowSite> {
    let call = MethodCall::of(node)?;
    if call.method != "filter" || file.declares("filter") || plain_name(call.receiver).is_none() {
        return None;
    }
    let bits = characters(&call.argument, file)?;
    let name = proof(bits & (DIGITS | WORD | NAME))?;
    Some(site(name, vec![node.span], node.span))
}

/// The platform's XML escaping with its own entities: no character of the text is markup.
fn escaped(node: &SyntaxNode, file: &File) -> Option<FlowSite> {
    let (name, arguments) = call(node)?;
    let [allocator, text, entities] = arguments[..] else { return None };
    let value = child(text, "expression")?;
    let platform = name == XML_ESCAPER && !file.declares(XML_ESCAPER);
    let default = |argument: &SyntaxNode| matches!(compact(argument).as_str(), "nil" | "kCFAllocatorDefault");
    (platform && default(allocator) && default(entities) && simple(value)).then(|| site("swift:xml", vec![node.span], node.span))
}

/// `condition ? "a" : "b"`: what the condition reads is no part of the value.
pub(super) fn ternary(node: &SyntaxNode) -> Option<FlowSite> {
    let rest = child(node, "binary_expressions")?;
    let mut parts = Vec::new();
    flatten(rest, &mut parts);
    let at = parts.iter().position(|p| child(p, "conditional_operator").is_some())?;
    if at + 1 != parts.len() || !literal_branches(parts[at]) {
        return None;
    }
    // past an assignment, the condition begins at the assigned value
    let start = parts[..at].iter().rposition(|p| assigns(p));
    let first = match start {
        Some(assigned) => child(parts[assigned], "prefix_expression")?,
        None => child(node, "prefix_expression")?,
    };
    let condition = &parts[start.map_or(0, |assigned| assigned + 1)..at];
    if !simple(first) || !condition.iter().all(|p| simple(p)) {
        return None;
    }
    let last = condition.last().copied().unwrap_or(first);
    Some(fixed(between(&first.span, &last.span)))
}

fn flatten<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for c in &node.children {
        match c.kind.as_str() {
            "binary_expression" => found.push(c),
            "binary_expressions" => flatten(c, found),
            _ => {}
        }
    }
}

fn assigns(part: &SyntaxNode) -> bool {
    child(part, "binary_operator").is_none() && child(part, "conditional_operator").is_none()
}

fn literal_branches(part: &SyntaxNode) -> bool {
    let choice = child(part, "conditional_operator").and_then(|c| child(c, "expression"));
    let other = child(part, "prefix_expression");
    choice.is_some_and(is_literal) && other.is_some_and(|o| literal_text(o).is_some())
}

fn fixed(span: Span) -> FlowSite {
    site("swift:fixed", vec![span], span)
}
