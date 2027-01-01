//! String building that may assemble a query: concatenation and f-strings with a `?`.

use super::super::fstring::{is_f_string, names};
use super::super::spans::within;
use super::super::syntax::{THREE_PARTS, text};
use super::tokens::joined_text;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};

const QUERY: &str = "?";

/// The operands of `a + b + c`, when the node is a sum of at least two.
pub fn operands_of(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    if node.kind == "expr" {
        operands(node, &mut found);
    }
    if found.len() > 1 { found } else { Vec::new() }
}

fn operands<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    let parts = &node.children;
    let sum = node.kind == "expr" && parts.len() == THREE_PARTS && text(&parts[1]) == "+";
    if sum {
        operands(&parts[0], out);
        operands(&parts[2], out);
    } else {
        out.push(node);
    }
}

/// The site of a query part, when the node builds a string that holds a `?`.
pub fn query_part(node: &SyntaxNode) -> Option<FlowSite> {
    let parts = if node.kind == "expr" {
        concatenation(node)
    } else {
        f_string(node)
    };
    (!parts.is_empty()).then(|| FlowSite {
        kind: FlowSiteKind::QueryPart,
        name: QUERY.into(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: parts.into(),
        span: node.span,
    })
}

fn concatenation(node: &SyntaxNode) -> Vec<Span> {
    let mut after = Vec::new();
    let mut query = false;
    for operand in operands_of(node) {
        if is_string(operand) {
            query |= joined_text(operand).contains('?');
        } else if query {
            after.push(operand.span);
        }
    }
    after
}

fn is_string(part: &SyntaxNode) -> bool {
    let written = joined_text(part);
    let body = written.trim_start_matches(['r', 'R', 'b', 'B', 'u', 'U']);
    body.starts_with(['\'', '"'])
}

fn f_string(node: &SyntaxNode) -> Vec<Span> {
    let word = text(node);
    if !node.children.is_empty() || !is_f_string(word) {
        return Vec::new();
    }
    let characters: Vec<char> = word.chars().collect();
    let Some(mark) = literal_mark(&characters) else {
        return Vec::new();
    };
    names(&characters)
        .into_iter()
        .filter(|used| used.from > mark)
        .map(|used| within(&node.span, &characters, used.from, used.to))
        .collect()
}

fn literal_mark(characters: &[char]) -> Option<usize> {
    let mut depth = 0_i32;
    for (index, current) in characters.iter().enumerate() {
        match current {
            '{' => depth += 1,
            '}' => depth -= 1,
            '?' if depth == 0 => return Some(index),
            _ => {}
        }
    }
    None
}
