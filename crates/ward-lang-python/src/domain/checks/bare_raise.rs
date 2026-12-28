//! A bare `raise` outside an exception handler. Under a test of `sys.exc_info()` (or
//! `sys.exception()`) that finds an exception, one is active, so it is left alone.
use super::helpers::of_kinds;
use super::local_bindings::binding;
use super::support::Hit;
use crate::domain::flow::{Aliases, import_aliases};
use crate::domain::syntax::{BRANCH_BLOCK_OFFSET, text, unwrap, words};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::Visit;

/// The functions that give the exception being handled.
const ACTIVE: [&str; 2] = ["sys.exc_info", "sys.exception"];

struct File<'t> {
    root: &'t SyntaxNode,
    aliases: Aliases,
}

/// A bare `raise` with no `try` around it in its function and no test that an exception is active.
pub fn misplaced_bare_raise(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let file = File { root, aliases: import_aliases(root, Some(unit.path())) };
    of_kinds(root, &["raise_stmt"])
        .into_iter()
        // a `raise` statement with nothing to raise is its keyword alone
        .filter(|visit| words(visit.node) == ["raise"] && !in_try(&visit.ancestors) && !file.tested_active(visit))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// Whether a `try` statement of the same function encloses the place, or one encloses the
/// function itself directly.
fn in_try(ancestors: &[&SyntaxNode]) -> bool {
    for index in (0..ancestors.len()).rev() {
        match ancestors[index].kind.as_str() {
            "try_stmt" => return true,
            "funcdef" | "classdef" => return index > 0 && ancestors[index - 1].kind == "try_stmt",
            _ => {}
        }
    }
    false
}

/// Whether a condition says that an exception is active, or that none is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Says {
    Active,
    Absent,
    Nothing,
}

impl<'t> File<'t> {
    /// Whether an `if` of the same function leads to the place only with an exception active.
    fn tested_active(&self, visit: &Visit<'t>) -> bool {
        let mut inner = visit.node;
        for node in visit.ancestors.iter().rev() {
            if matches!(node.kind.as_str(), "funcdef" | "classdef" | "lambdef") {
                return false;
            }
            if node.kind == "if_stmt" && self.branch_is_active(visit, node, inner) {
                return true;
            }
            inner = node;
        }
        false
    }

    /// Whether the branch of `statement` that holds `block` runs only with an exception active.
    fn branch_is_active(&self, visit: &Visit<'t>, statement: &'t SyntaxNode, block: &SyntaxNode) -> bool {
        let parts = &statement.children;
        let Some(at) = parts.iter().position(|part| std::ptr::eq(part, block)) else { return false };
        match (at.checked_sub(BRANCH_BLOCK_OFFSET).map(|keyword| text(&parts[keyword])), at.checked_sub(2).map(|keyword| text(&parts[keyword]))) {
            (Some("if" | "elif"), _) => self.says(visit, &parts[at - 2]) == Says::Active,
            // the `else` block: an earlier condition is false there, so its absence test failed
            (_, Some("else")) => parts.iter().enumerate().any(|(keyword, part)| {
                matches!(text(part), "if" | "elif") && self.says(visit, &parts[keyword + 1]) == Says::Absent
            }),
            _ => false,
        }
    }

    fn says(&self, visit: &Visit<'t>, condition: &'t SyntaxNode) -> Says {
        let condition = unwrap(condition);
        match condition.kind.as_str() {
            // every operand of an `and` holds in the branch; one that proves it is enough
            "and_test" => {
                let proven = condition.children.iter().any(|operand| self.says(visit, operand) == Says::Active);
                if proven { Says::Active } else { Says::Nothing }
            }
            "or_test" => Says::Nothing,
            "not_test" => match condition.children.get(1).map(|operand| self.says(visit, operand)) {
                Some(Says::Active) => Says::Absent,
                Some(Says::Absent) => Says::Active,
                _ => Says::Nothing,
            },
            _ if !self.reads_active(visit, condition) => Says::Nothing,
            _ if asks_for_none(condition) => Says::Absent,
            _ => Says::Active,
        }
    }

    /// Whether the expression calls one of the functions, or reads a local that holds its result.
    fn reads_active(&self, visit: &Visit<'t>, node: &SyntaxNode) -> bool {
        if self.is_call(node) {
            return true;
        }
        if node.kind == "name" {
            return self.holds_active(visit, &crate::domain::syntax::identifier(node));
        }
        // the name after a dot is a member, not a local
        let member = node.kind == "trailer" && node.children.first().map_or("", text) == ".";
        !member && node.children.iter().any(|child| self.reads_active(visit, child))
    }

    /// Whether every value of the local is what one of the functions gives, or a part of it.
    fn holds_active(&self, visit: &Visit<'t>, name: &str) -> bool {
        binding(self.root, &visit.ancestors, name).is_some_and(|bound| {
            let mut values = bound.values.iter().chain(&bound.unpacked).peekable();
            bound.parameter.is_none() && !bound.other && values.peek().is_some() && values.all(|value| self.is_call(unwrap(value)))
        })
    }

    /// Whether `node` is `sys.exc_info()`, `sys.exception()` or a subscript of one, by the imports.
    fn is_call(&self, node: &SyntaxNode) -> bool {
        if node.kind != "atom_expr" {
            return false;
        }
        let all = words(node);
        let Some(open) = all.iter().position(|word| word == "(") else { return false };
        let written = all[..open].concat();
        let (head, rest) = written.split_once('.').map_or((written.as_str(), None), |(head, rest)| (head, Some(rest)));
        let resolved = self.aliases.get(head).map(|target| rest.map_or_else(|| target.clone(), |rest| format!("{target}.{rest}")));
        resolved.is_some_and(|name| ACTIVE.contains(&name.as_str()))
    }
}

/// Whether a comparison asks for no exception: `... is None`, `... == None` or
/// `... == (None, None, None)`.
fn asks_for_none(condition: &SyntaxNode) -> bool {
    let [_, operator, value] = condition.children.as_slice() else { return false };
    matches!(words(operator).concat().as_str(), "is" | "==") && words(value).iter().any(|word| word == "None")
}
