//! What the tokens alone cannot tell, read from the tree: which `<` and `>` are generic brackets,
//! which `|` delimit closure parameters or separate pattern alternatives, the braces of a `use`
//! group, the `]` that ends an attribute and the tokens inside a macro's brackets.

use super::parse::{Token, is_rule};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The part a token plays in the syntax, when the tokens do not show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    None,
    OpenAttached,
    OpenQualified,
    CloseAngle,
    ClosureOpen,
    ClosureClose,
    UseBrace,
    PatternBar,
    /// The `]` of an attribute: no operand, so an operator after it is a prefix.
    AttributeClose,
    Macro,
}

/// The roles being filled, with the position of every token by its byte start.
struct Marks<'a> {
    text: &'a str,
    positions: HashMap<usize, usize>,
    roles: Vec<Role>,
}

/// Reads the role of every token, by token position.
pub(super) fn of(text: &str, tokens: &[Token], root: &SyntaxNode) -> Vec<Role> {
    let mut marks = Marks {
        text,
        positions: tokens.iter().enumerate().map(|(i, t)| (t.start, i)).collect(),
        roles: vec![Role::None; tokens.len()],
    };
    // The order of the Java walk: a node, then its children from the last, so inner nodes win.
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        mark(node, &mut marks);
        pending.extend(node.children.iter().filter(|c| is_rule(c)));
    }
    marks.roles
}

impl Marks<'_> {
    fn position(&self, leaf: &SyntaxNode) -> Option<usize> {
        let start = leaf.span.byte_range(self.text)?.start;
        self.positions.get(&start).copied()
    }

    fn set(&mut self, leaf: &SyntaxNode, role: Role) {
        if let Some(at) = self.position(leaf) {
            self.roles[at] = role;
        }
    }

    fn range(&mut self, from: usize, to: usize, role: Role) {
        for at in from..to.min(self.roles.len()) {
            self.roles[at] = role;
        }
    }
}

fn terminals<'a>(node: &'a SyntaxNode, kind: &'a str) -> impl Iterator<Item = &'a SyntaxNode> {
    node.children
        .iter()
        .filter(move |c| c.kind == kind && c.fields.contains_key("text"))
}

fn mark(node: &SyntaxNode, marks: &mut Marks) {
    match node.kind.as_str() {
        "genericParams" | "genericArgs" | "useBound" => angles(node, Role::OpenAttached, marks),
        "qualifiedPathType" => angles(node, Role::OpenQualified, marks),
        "closureExpression" => {
            for (index, pipe) in terminals(node, "'|'").enumerate() {
                let role = if index == 0 { Role::ClosureOpen } else { Role::ClosureClose };
                marks.set(pipe, role);
            }
        }
        "useTree" => {
            for kind in ["'{'", "'}'"] {
                terminals(node, kind).for_each(|brace| marks.set(brace, Role::UseBrace));
            }
        }
        "pattern" => terminals(node, "'|'").for_each(|bar| marks.set(bar, Role::PatternBar)),
        "outerAttribute" | "innerAttribute" => {
            terminals(node, "']'").for_each(|close| marks.set(close, Role::AttributeClose));
        }
        "macroInvocationSemi" => delimiters(node, marks),
        "delimTokenTree" | "macroRulesDef" => {
            if let (Some(first), Some(last)) = (first_token(node, marks), last_token(node, marks)) {
                marks.range(first + 1, last, Role::Macro);
            }
        }
        _ => {}
    }
}

fn angles(node: &SyntaxNode, open: Role, marks: &mut Marks) {
    terminals(node, "'<'").for_each(|lt| marks.set(lt, open));
    terminals(node, "'>'").for_each(|gt| marks.set(gt, Role::CloseAngle));
}

/// The brackets of a macro statement are direct children of its rule, so the span is found.
fn delimiters(node: &SyntaxNode, marks: &mut Marks) {
    let mut first = None;
    let mut last = None;
    for child in node.children.iter().filter(|c| c.fields.contains_key("text")) {
        let Some(at) = marks.position(child) else {
            continue;
        };
        let kind = child.kind.as_str();
        if first.is_none() && matches!(kind, "'('" | "'['" | "'{'") {
            first = Some(at);
        } else if matches!(kind, "')'" | "']'" | "'}'") {
            last = Some(at);
        }
    }
    // Java marks from `first + 1` with -1 for none, so a missing opener starts at 0.
    let from = first.map_or(0, |at| at + 1);
    if let Some(to) = last {
        marks.range(from, to, Role::Macro);
    }
}

fn first_token(node: &SyntaxNode, marks: &Marks) -> Option<usize> {
    if node.children.is_empty() {
        return (node.fields.contains_key("text") && node.kind != "comment")
            .then(|| marks.position(node))
            .flatten();
    }
    node.children.iter().find_map(|c| first_token(c, marks))
}

fn last_token(node: &SyntaxNode, marks: &Marks) -> Option<usize> {
    if node.children.is_empty() {
        return (node.fields.contains_key("text") && node.kind != "comment")
            .then(|| marks.position(node))
            .flatten();
    }
    node.children.iter().rev().find_map(|c| last_token(c, marks))
}
