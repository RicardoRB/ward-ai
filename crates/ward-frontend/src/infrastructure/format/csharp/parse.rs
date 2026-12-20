//! One parsed C# source for the formatter: its tokens and comments in order, and what the walk of
//! the `CSharpParser.g4` tree knows of each token (`CSharpTreeWalk`): its spacing role, the
//! interpolated string it belongs to, and the extra indent levels of statement bodies that are not
//! blocks and of switch sections.

use super::directives::add_directive_items;
use super::roles::{Role, role_of};
use crate::infrastructure::csharp::CSharpFrontend;
use std::collections::HashMap;
use ward_analysis_api::domain::format::FormatRule;
use ward_analysis_api::domain::ir::SyntaxNode;

/// A token or comment of the source.
pub(super) struct Item {
    /// The source text, with `\r\n` read as `\n`.
    pub(super) text: String,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) line: usize,
    pub(super) comment: bool,
    pub(super) skipped: bool,
    /// The token kind of the lexer.
    pub(super) kind: String,
    pub(super) role: Role,
    /// The interpolated string the token is part of.
    pub(super) string: Option<usize>,
    /// The extra indent levels of the token.
    pub(super) extra: usize,
}

pub(super) struct Parsed {
    pub(super) items: Vec<Item>,
    pub(super) rules: Vec<FormatRule>,
}

/// Parses `source`, or returns the line of its first syntax error.
pub(super) fn parse(source: &str) -> Result<Parsed, usize> {
    let tree = CSharpFrontend::shape_text(source).map_err(|(line, _)| line)?;
    let mut walk = Walk::default();
    walk.visit(&tree, None, source);
    let mut items = walk.items;
    add_directive_items(source, &mut items);
    items.sort_by_key(|item| item.start);
    let index: HashMap<usize, usize> =
        items.iter().enumerate().map(|(i, item)| (item.start, i)).collect();
    let mut levels = vec![0_i64; items.len() + 1];
    for (from, to) in walk.extra {
        if let (Some(&first), Some(&last)) = (index.get(&from), index.get(&to)) {
            levels[first] += 1;
            levels[last + 1] -= 1;
        }
    }
    let mut running = 0;
    for (item, level) in items.iter_mut().zip(levels) {
        running += level;
        item.extra = usize::try_from(running).unwrap_or(0);
    }
    Ok(Parsed {
        items,
        rules: walk.rules,
    })
}

fn is_hidden(node: &SyntaxNode) -> bool {
    node.kind == "comment" || node.kind == "skipped"
}

fn is_token(node: &SyntaxNode) -> bool {
    node.fields.contains_key("text") && !is_hidden(node)
}

/// The children that are tokens or rules: the children of the ANTLR context.
fn parts(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children.iter().filter(|c| !is_hidden(c)).collect()
}

/// The text of a node as ANTLR's `getText` gives it: its tokens joined.
fn joined(node: &SyntaxNode) -> String {
    if is_token(node) {
        return node.fields.get("text").cloned().unwrap_or_default();
    }
    parts(node).into_iter().map(joined).collect()
}

fn first_token(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if is_token(node) {
        return Some(node);
    }
    parts(node).into_iter().find_map(first_token)
}

fn last_token(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if is_token(node) {
        return Some(node);
    }
    parts(node).into_iter().rev().find_map(last_token)
}

#[derive(Default)]
struct Walk {
    items: Vec<Item>,
    rules: Vec<FormatRule>,
    /// The first and last token start of each range with one more indent level.
    extra: Vec<(usize, usize)>,
    strings: usize,
    in_string: bool,
}

impl Walk {
    fn visit(&mut self, node: &SyntaxNode, parent: Option<&SyntaxNode>, source: &str) {
        if is_hidden(node) {
            self.hidden(node, source);
            return;
        }
        self.rules.push(FormatRule {
            kind: node.kind.to_string(),
            line: node.span.start_line(),
        });
        if node.children.is_empty() {
            return;
        }
        self.mark_extra(node, parent, source);
        let entered = node.kind == "interpolated_string_expression" && !self.in_string;
        if entered {
            self.in_string = true;
            self.strings += 1;
        }
        let mut position = 0;
        for c in &node.children {
            if is_hidden(c) {
                self.hidden(c, source);
                continue;
            }
            if is_token(c) {
                self.token(node, parent, position, c, source);
            } else {
                self.visit(c, Some(node), source);
            }
            position += 1;
        }
        if entered {
            self.in_string = false;
        }
    }

    fn token(
        &mut self,
        context: &SyntaxNode,
        parent: Option<&SyntaxNode>,
        position: usize,
        token: &SyntaxNode,
        source: &str,
    ) {
        if token.kind == "EOF" {
            return;
        }
        let Some(range) = token.span.byte_range(source) else {
            return;
        };
        let raw = token.fields.get("text").map_or("", String::as_str);
        let (role, string) = if self.in_string {
            (Role::None, Some(self.strings))
        } else {
            (role_of(context, parent, position, raw), None)
        };
        self.items.push(Item {
            text: source[range.clone()].replace("\r\n", "\n"),
            start: range.start,
            end: range.end,
            line: token.span.start_line(),
            comment: false,
            skipped: false,
            kind: token.kind.to_string(),
            role,
            string,
            extra: 0,
        });
    }

    fn hidden(&mut self, node: &SyntaxNode, source: &str) {
        let Some(range) = node.span.byte_range(source) else {
            return;
        };
        self.items.push(Item {
            text: source[range.clone()].replace("\r\n", "\n"),
            start: range.start,
            end: range.end,
            line: node.span.start_line(),
            comment: true,
            skipped: node.kind == "skipped",
            kind: "comment".to_owned(),
            role: Role::None,
            string: None,
            extra: 0,
        });
    }

    /// Adds one level to the tokens of a statement body that is not a block, and to a section.
    fn mark_extra(&mut self, node: &SyntaxNode, parent: Option<&SyntaxNode>, source: &str) {
        let body = node.kind == "embedded_statement" && is_indented_body(node, parent);
        let section = node.kind == "statement_list"
            && parent.is_some_and(|p| p.kind == "switch_section");
        if !(body || section) {
            return;
        }
        let start = first_token(node).and_then(|t| t.span.byte_range(source));
        let stop = last_token(node).and_then(|t| t.span.byte_range(source));
        if let (Some(start), Some(stop)) = (start, stop) {
            self.extra.push((start.start, stop.start));
        }
    }
}

/// A body that follows its statement keyword, but not a block and not an `else if`.
fn is_indented_body(node: &SyntaxNode, parent: Option<&SyntaxNode>) -> bool {
    let Some(parent) = parent else {
        return false;
    };
    let inner = parts(node);
    let first = inner.first().filter(|c| !is_token(c)).map(|c| c.kind.as_str());
    if parent.kind == "statement" || first == Some("block") {
        return false;
    }
    let siblings = parts(parent);
    let index = siblings.iter().position(|s| std::ptr::eq(*s, node)).unwrap_or(0);
    let after_else = index > 0 && joined(siblings[index - 1]) == "else";
    !(after_else && first == Some("selection_statement"))
}

/// The tokens joined of the children of `creation` before `context`.
pub(super) fn text_before(creation: &SyntaxNode, context: &SyntaxNode) -> String {
    parts(creation)
        .into_iter()
        .take_while(|c| !std::ptr::eq(*c, context))
        .map(joined)
        .collect()
}
