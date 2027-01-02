//! Loop variables that the body or a nested loop changes.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::jsyntax::{assignment_target, assignments};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const STATEMENT: &str = "statement";

const FOR_CONTROL: &str = "forControl";

const DENY: &str = "deny";

const FIRST_ONLY: &str = "firstOnly";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// The loop variable of a `for` statement: its name, and whether it is an enhanced `for` variable.
fn loop_variable(statement: &SyntaxNode) -> Option<(String, bool)> {
    let control = kid(statement, FOR_CONTROL)?;
    if let Some(enhanced) = kid(control, "enhancedForControl") {
        let id = kid(enhanced, "variableDeclaratorId")?.children.first()?;
        return Some((text(id), true));
    }
    let declarator = all_descendants(control)
        .into_iter()
        .find(|n| n.kind == "variableDeclarator")?;
    let id = all_descendants(declarator)
        .into_iter()
        .find(|n| n.kind == "identifier")?;
    Some((text(id), false))
}

fn in_first_statement(body: &SyntaxNode, assignment: &SyntaxNode) -> bool {
    all_descendants(body)
        .into_iter()
        .find(|n| n.kind == "blockStatement")
        .is_some_and(|first| {
            all_descendants(first)
                .into_iter()
                .any(|n| std::ptr::eq(n, assignment))
        })
}

fn reassigned_in_loop(statement: &SyntaxNode, modes: (&str, &str)) -> Vec<Hit> {
    let Some((name, enhanced)) = loop_variable(statement) else {
        return Vec::new();
    };
    let mode = if enhanced { modes.1 } else { modes.0 };
    let Some(body) = statement
        .children
        .last()
        .filter(|_| mode == DENY || mode == FIRST_ONLY)
    else {
        return Vec::new();
    };
    assignments(body)
        .into_iter()
        .filter(|a| {
            assignment_target(a) == name && !(mode == FIRST_ONLY && in_first_statement(body, a))
        })
        .map(|a| Hit::with(a.span, name.clone()))
        .collect()
}

/// A loop variable that the loop body assigns; each mode is `allow`, `deny` or (for `for-each`) `firstOnly`.
pub fn avoid_reassigning_loop_variables(for_mode: String, foreach_mode: String) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .flat_map(|v| reassigned_in_loop(v.node, (&for_mode, &foreach_mode)))
            .collect()
    })
}

fn init_names(control: &SyntaxNode) -> BTreeSet<String> {
    kids(control, "forInit")
        .into_iter()
        .flat_map(all_descendants)
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

fn updated_names(control: &SyntaxNode, write: &Builtin) -> Vec<String> {
    let Some(list) = control
        .children
        .last()
        .filter(|c| c.kind == "expressionList")
    else {
        return Vec::new();
    };
    text(list)
        .split(',')
        .filter_map(|part| {
            let found = write.captures(part)?;
            let name = if found.text(1).is_empty() {
                found.text(2)
            } else {
                found.text(1)
            };
            Some(name.to_owned())
        })
        .collect()
}

/// A `for` loop whose update changes the variable of an enclosing `for` loop.
pub fn jumbled_incrementer() -> FindBoxed {
    let write =
        pattern("^(?:(?:\\+\\+|--)(\\w+)|(\\w+)(?:\\+\\+|--|(?:[-+*/%&|^]|<<|>>>?)?=(?!=)))");
    Box::new(move |root, _| {
        visits(root, &|k| k == FOR_CONTROL)
            .into_iter()
            .filter_map(|visit| {
                let own = init_names(visit.node);
                let (loop_node, enclosing) = visit.ancestors.split_last()?;
                let outer: BTreeSet<String> = enclosing
                    .iter()
                    .flat_map(|a| kids(a, FOR_CONTROL))
                    .flat_map(init_names)
                    .collect();
                updated_names(visit.node, &write)
                    .iter()
                    .any(|name| outer.contains(name) && !own.contains(name))
                    .then(|| Hit::at(loop_node.span))
            })
            .collect()
    })
}
