//! How often a value is used along one path of a method: the most `events` that a run of the
//! statements can meet, from the start of the block to a return, a throw or its end. A path here
//! is a choice of branch of each `if`, `switch` and `?:`, one pass over each loop body, and the
//! try block with its finally. The catch clauses, the code after a `break`, `continue` or `goto`,
//! and nested lambdas and local functions are left out, so the count is never above what a real run
//! can reach; a rule that reports on two or more events reports a run that exists, unless the
//! conditions of two branches exclude each other.

use super::tree::DEFERRED;
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The events a node stands for by itself, counted on each node of an expression.
pub(super) type Events<'e> = &'e dyn Fn(&SyntaxNode) -> u32;

/// The events met along the paths that end normally, and along the paths that leave early.
struct Paths {
    /// The most events of a path that reaches the end of the statement; none when none does.
    fall: Option<u32>,
    /// The most events of a path that leaves the method or the loop from inside the statement.
    exit: u32,
}

impl Paths {
    fn leaf(count: u32) -> Self {
        Self { fall: Some(count), exit: 0 }
    }

    fn leaves(count: u32) -> Self {
        Self { fall: None, exit: count }
    }

    /// The paths of `self` followed by the paths of `next`.
    fn then(self, next: Self) -> Self {
        let exit = self.exit.max(self.fall.map_or(0, |f| f + next.exit));
        Self { fall: self.fall.zip(next.fall).map(|(a, b)| a + b), exit }
    }

    /// Either of the two.
    fn or(self, other: Self) -> Self {
        Self { fall: self.fall.into_iter().chain(other.fall).max(), exit: self.exit.max(other.exit) }
    }

    fn plus(self, count: u32) -> Self {
        Self { fall: self.fall.map(|f| f + count), exit: self.exit + count }
    }

    fn most(&self) -> u32 {
        self.fall.unwrap_or(0).max(self.exit)
    }
}

/// The most events along one path through the statements of `block`.
pub(super) fn most_events(block: &SyntaxNode, events: Events<'_>) -> u32 {
    statement(block, events).most()
}

/// The events inside an expression: every node counts, a `?:` counts its condition and its
/// likelier branch, and a lambda or local function counts nothing.
fn expression(node: &SyntaxNode, events: Events<'_>) -> u32 {
    if DEFERRED.contains(&node.kind.as_str()) {
        return 0;
    }
    let own = events(node);
    match node.children.as_slice() {
        [condition, question, then, colon, otherwise] if node.kind == "conditional_expression" && text(question) == "?" && text(colon) == ":" => {
            own + expression(condition, events) + expression(then, events).max(expression(otherwise, events))
        }
        _ => own + node.children.iter().map(|c| expression(c, events)).sum::<u32>(),
    }
}

fn statement(node: &SyntaxNode, events: Events<'_>) -> Paths {
    match node.kind.as_str() {
        "block" | "statement_list" | "embedded_statement" | "statement" | "declaration_statement" | "selection_statement" | "iteration_statement" | "jump_statement" => sequence(&node.children, events),
        "if_statement" => branch(node, events),
        "return_statement" | "throw_statement" => Paths::leaves(expression(node, events)),
        "break_statement" | "continue_statement" | "goto_statement" => Paths::leaves(0),
        "foreach_statement" | "for_statement" | "while_statement" | "do_statement" => looped(node, events),
        "switch_statement" => switched(node, events),
        "try_statement" => tried(node, events),
        "expression_statement" if throws(node) => Paths::leaves(expression(node, events)),
        "local_function_declaration" => Paths::leaf(0),
        _ if has_statement(node) => guarded(node, events),
        _ => Paths::leaf(expression(node, events)),
    }
}

/// Whether the node holds a statement below it that is not a plain expression.
fn has_statement(node: &SyntaxNode) -> bool {
    node.children.iter().any(|c| matches!(c.kind.as_str(), "block" | "embedded_statement" | "statement_list" | "statement" | "declaration_statement"))
}

fn sequence<'a>(nodes: impl IntoIterator<Item = &'a SyntaxNode>, events: Events<'_>) -> Paths {
    nodes.into_iter().fold(Paths::leaf(0), |paths, n| paths.then(statement(n, events)))
}

/// A statement that wraps others around a header: `using`, `lock`, `checked`, a label, or the
/// `embedded_statement` and `declaration_statement` wrappers.
fn guarded(node: &SyntaxNode, events: Events<'_>) -> Paths {
    let (inner, header): (Vec<&SyntaxNode>, Vec<&SyntaxNode>) = node.children.iter().partition(|c| is_inner(c));
    let head: u32 = header.into_iter().map(|h| expression(h, events)).sum();
    let body = inner.into_iter().fold(Paths::leaf(0), |paths, n| paths.then(statement(n, events)));
    body.plus(head)
}

fn is_inner(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "block" | "embedded_statement" | "statement_list" | "statement" | "declaration_statement")
}

/// `throw ...;`, which the grammar writes as an expression statement.
fn throws(node: &SyntaxNode) -> bool {
    child(node, "statement_expression").is_some_and(|e| text(e).starts_with("throw"))
}

fn branch(node: &SyntaxNode, events: Events<'_>) -> Paths {
    let condition = child(node, "boolean_expression").map_or(0, |c| expression(c, events));
    let mut arms = children(node, "embedded_statement").map(|a| statement(a, events));
    let then = arms.next().unwrap_or_else(|| Paths::leaf(0));
    let otherwise = arms.next().unwrap_or_else(|| Paths::leaf(0));
    then.or(otherwise).plus(condition)
}

/// One pass over the body, with the events of the header.
fn looped(node: &SyntaxNode, events: Events<'_>) -> Paths {
    let head: u32 = node.children.iter().filter(|c| c.kind != "embedded_statement").map(|c| expression(c, events)).sum::<u32>();
    let body = children(node, "embedded_statement").map(|b| statement(b, events)).fold(Paths::leaf(0), Paths::then);
    Paths { fall: Some(head + body.fall.unwrap_or(0)), exit: head + body.exit.max(body.fall.unwrap_or(0)) }
}

/// The sections as alternatives, each without the `break` that ends it.
fn switched(node: &SyntaxNode, events: Events<'_>) -> Paths {
    let head = child(node, "selector_expression").map_or(0, |h| expression(h, events));
    let mut sections = Vec::new();
    collect_sections(node, &mut sections);
    let arms = sections.into_iter().filter_map(|s| child(s, "statement_list")).map(|list| {
        let ends_with_break = list.children.last().is_some_and(|last| text(last).trim() == "break;");
        sequence(&list.children[..list.children.len() - usize::from(ends_with_break)], events)
    });
    arms.reduce(Paths::or).unwrap_or_else(|| Paths::leaf(0)).plus(head)
}

fn collect_sections<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for c in &node.children {
        if c.kind == "switch_section" {
            found.push(c);
        } else if c.kind == "switch_block" {
            collect_sections(c, found);
        }
    }
}

/// The try block followed by the finally block.
fn tried(node: &SyntaxNode, events: Events<'_>) -> Paths {
    let block = child(node, "block").map(|b| statement(b, events)).unwrap_or_else(|| Paths::leaf(0));
    let finally = child(node, "finally_clause").and_then(|f| child(f, "block")).map(|b| statement(b, events)).unwrap_or_else(|| Paths::leaf(0));
    block.then(finally)
}
