//! Writes to the bound of a `for` range that leave the loop at once: each is followed by `break`, so no later turn
//! could have read the bound.
use crate::domain::trees::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The loops of the file whose writes to a bound of their range are each followed by a `break` of that loop.
pub fn writes_that_leave(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "iteratorLoopExpression" && leaves_after_each_write(node) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, found));
}

fn leaves_after_each_write(for_loop: &SyntaxNode) -> bool {
    let (Some(range), Some(body)) = (child(for_loop, "expression"), child(for_loop, "blockExpression")) else {
        return false;
    };
    let bounds: Vec<String> = range.children.iter().filter(|c| c.kind == "expression").map(text).collect();
    let mut writes = Writes::default();
    writes.count(body, &bounds, false);
    writes.all > 0 && writes.all == writes.leaving
}

#[derive(Default)]
struct Writes {
    all: usize,
    leaving: usize,
}

impl Writes {
    /// `nested` is whether a loop inside the body holds `node`, so that a `break` there does not leave this one.
    fn count(&mut self, node: &SyntaxNode, bounds: &[String], nested: bool) {
        if is_write(node, bounds) {
            self.all += 1;
        }
        let code: Vec<&SyntaxNode> = node.children.iter().filter(|c| c.kind != "comment").collect();
        if !nested && node.kind == "statements" {
            self.leaving += code
                .windows(2)
                .filter(|pair| is_write_statement(pair[0], bounds) && text(pair[1]).starts_with("break"))
                .count();
        }
        let nested = nested || node.kind == "loopExpression";
        code.iter().for_each(|c| self.count(c, bounds, nested));
    }
}

fn is_write(node: &SyntaxNode, bounds: &[String]) -> bool {
    node.kind == "expression"
        && node.children.iter().any(|c| matches!(c.kind.as_str(), "'='" | "compoundAssignOperator"))
        && node.children.first().is_some_and(|target| bounds.contains(&text(target)))
}

fn is_write_statement(node: &SyntaxNode, bounds: &[String]) -> bool {
    is_write(node, bounds)
        || matches!(node.kind.as_str(), "statement" | "expressionStatement")
            && node.children.first().is_some_and(|inner| is_write_statement(inner, bounds))
}
