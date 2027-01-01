//! The locals and constants of one file whose text is known where a header is written: declared
//! with string literals, and mentioned nowhere else but as the value of a header.

use crate::domain::syntax::{child, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The text of each such name, in lower case and with its quotes, and where it is visible.
#[derive(Default)]
pub struct Literals {
    by_name: BTreeMap<String, (usize, usize, String)>,
}

impl Literals {
    pub fn of(root: &SyntaxNode) -> Self {
        let mut declared = Vec::new();
        declarations(root, root.span, &mut declared);
        let mut mentions: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        count(root, &[], &mut mentions);
        let by_name = declared
            .into_iter()
            // one mention declares it and every other one is the value of a header
            .filter(|(name, ..)| mentions.get(name).is_some_and(|(all, headers)| *all == headers + 1))
            .map(|(name, scope, value)| (name, (scope.start_offset(), scope.end_offset(), value)))
            .collect();
        Self { by_name }
    }

    /// The text of the name `written`, in lower case, where `at` uses it.
    pub fn text(&self, written: &str, at: &Span) -> Option<&str> {
        let (start, end, value) = self.by_name.get(written)?;
        (*start <= at.start_offset() && at.end_offset() <= *end).then_some(value.as_str())
    }
}

/// Each local or constant declared with literals, with the block or class body that holds it.
fn declarations(node: &SyntaxNode, scope: Span, found: &mut Vec<(String, Span, String)>) {
    let scope = if matches!(node.kind.as_str(), "block" | "class_body") { node.span } else { scope };
    if matches!(node.kind.as_str(), "local_variable_declarator" | "constant_declarator")
        && let [name, _, value] = node.children.as_slice()
        && let Some(value) = joined(value)
    {
        found.push((text(name).to_ascii_lowercase(), scope, format!("\"{}\"", value.to_ascii_lowercase())));
    }
    node.children.iter().for_each(|part| declarations(part, scope, found));
}

/// The text of a string literal, or of a sum of them.
fn joined(node: &SyntaxNode) -> Option<String> {
    match node.children.as_slice() {
        [] if node.kind == "String_Literal" => text(node).strip_prefix('"')?.strip_suffix('"').map(str::to_owned),
        [only] => joined(only),
        [left, plus, right] if text(plus) == "+" => Some(joined(left)? + &joined(right)?),
        _ => None,
    }
}

/// For each name, how often the file mentions it and how often as the value of a header.
fn count<'a>(node: &'a SyntaxNode, outer: &[&'a SyntaxNode], found: &mut BTreeMap<String, (usize, usize)>) {
    let mut values = outer.to_vec();
    values.extend(header_value(node));
    if node.kind == "Simple_Identifier" {
        let mentioned = found.entry(text(node).to_ascii_lowercase()).or_default();
        mentioned.0 += 1;
        mentioned.1 += usize::from(values.iter().any(|value| value.span.start_offset() <= node.span.start_offset() && node.span.end_offset() <= value.span.end_offset()));
        return;
    }
    node.children.iter().for_each(|part| count(part, &values, found));
}

/// The argument or the assigned part of `….Headers.Append(name, value)` or `….Headers[name] = value`.
fn header_value(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let written = text(node);
    if let Some(list) = child(node, "argument_list") {
        let callee = node.children.first().map(text)?;
        let adds = [".Headers.Append", ".Headers.Add"].iter().any(|end| callee.ends_with(end));
        return adds.then(|| list.children.iter().rfind(|part| part.kind == "argument")).flatten();
    }
    let [to, _, value] = node.children.as_slice() else { return None };
    (written.contains(".Headers[") && text(to).contains(".Headers[")).then_some(value)
}
