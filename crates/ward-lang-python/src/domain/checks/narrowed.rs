//! Whether a place is reached only after a test found that a name holds an object of one of some
//! classes: `if isinstance(name, Class):`, `isinstance(name, Class) and ...`,
//! `... if isinstance(name, Class) else ...`, an earlier `assert isinstance(name, Class)` or an
//! earlier `if not isinstance(name, Class):` that leaves.
use crate::domain::syntax::{BRANCH_BLOCK_OFFSET, leaves, text, unwrap, words};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::Visit;

/// The statements after which the code below a guard is not reached.
const LEAVING: [&str; 4] = ["return_stmt", "raise_stmt", "continue_stmt", "break_stmt"];

struct Test<'a> {
    name: &'a str,
    classes: &'a BTreeSet<String>,
}

/// Whether a test in the same function proves that `name` is an instance of one of `classes` at
/// the place of the visit.
pub(super) fn narrowed(visit: &Visit<'_>, name: &str, classes: &BTreeSet<String>) -> bool {
    let test = Test { name, classes };
    let mut inner = visit.node;
    for node in visit.ancestors.iter().rev() {
        if matches!(node.kind.as_str(), "funcdef" | "classdef") {
            return false;
        }
        if test.proven_at(node, inner) {
            return true;
        }
        inner = node;
    }
    false
}

impl Test<'_> {
    /// Whether `node` leads to its child `inner` only when the test holds.
    fn proven_at(&self, node: &SyntaxNode, inner: &SyntaxNode) -> bool {
        let parts = &node.children;
        let Some(at) = parts.iter().position(|part| std::ptr::eq(part, inner)) else { return false };
        match node.kind.as_str() {
            "if_stmt" => at >= BRANCH_BLOCK_OFFSET && matches!(text(&parts[at - BRANCH_BLOCK_OFFSET]), "if" | "elif") && self.holds(&parts[at - 2]),
            "and_test" => parts[..at].iter().any(|operand| self.holds(operand)),
            "test" => at == 0 && parts.len() > 2 && text(&parts[1]) == "if" && self.holds(&parts[2]),
            _ => parts[..at].iter().any(|earlier| self.guards(earlier)),
        }
    }

    /// Whether the condition holds only for an instance of the classes.
    fn holds(&self, condition: &SyntaxNode) -> bool {
        let condition = unwrap(condition);
        if condition.kind == "and_test" {
            return condition.children.iter().any(|operand| self.holds(operand));
        }
        let words = words(condition);
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let ["isinstance", "(", name, ",", class @ .., ")"] = words.as_slice() else { return false };
        let class = class.concat();
        *name == self.name && (self.classes.contains(&class) || class == "self.__class__" || class == "type(self)")
    }

    /// Whether the statement is an `assert` of the test, or an `if` of its negation that leaves.
    fn guards(&self, statement: &SyntaxNode) -> bool {
        leaves(statement).first().is_some_and(|first| match first.kind.as_str() {
            "assert_stmt" => first.children.get(1).is_some_and(|condition| self.holds(condition)),
            "if_stmt" => self.leaves_otherwise(first),
            _ => false,
        })
    }

    fn leaves_otherwise(&self, statement: &SyntaxNode) -> bool {
        let [_, condition, _, block] = statement.children.as_slice() else { return false };
        let condition = unwrap(condition);
        let negated = condition.kind == "not_test" && condition.children.get(1).is_some_and(|operand| self.holds(operand));
        negated && leaves(block).last().is_some_and(|last| LEAVING.contains(&last.kind.as_str()))
    }
}
