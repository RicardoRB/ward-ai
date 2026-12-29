//! The branches of an `if`, or of a whole `if` / `else if` chain, that all open or all end with the same statement.
use super::Found;
use super::operands::code;
use crate::domain::trees::{child, children, leaves, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Methods and functions whose result is often a guard that keeps something held until it goes out of scope.
const GUARD_CALLS: [&str; 6] = ["lock", "read", "write", "borrow", "borrow_mut", "enter"];

/// An `if` with its `else if`s and its final `else`: the conditions and the blocks, in order.
struct Chain<'a> {
    conditions: Vec<&'a SyntaxNode>,
    blocks: Vec<&'a SyntaxNode>,
}

/// Every `if` chain with a final `else` whose branches all end, or all start, with the same call.
pub(super) fn branches_sharing_code(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, false, &mut found);
    found
}

/// Looks at each chain once, at its outermost `if`; `linked` says that `node` is an `else if`.
fn visit(node: &SyntaxNode, linked: bool, found: &mut Vec<Found>) {
    if node.kind == "ifExpression"
        && !linked
        && let Some(found_here) = chain(node).and_then(|chain| shared(&chain))
    {
        found.push(found_here);
    }
    let mut after_else = false;
    for c in &node.children {
        let link = node.kind == "ifExpression" && after_else && c.kind == "ifExpression";
        after_else |= c.kind == "'else'";
        visit(c, link, found);
    }
}

/// The chain that starts at `node`, when it ends in a plain `else` block.
fn chain(node: &SyntaxNode) -> Option<Chain<'_>> {
    let mut chain = Chain { conditions: Vec::new(), blocks: Vec::new() };
    let mut current = node;
    loop {
        let parts = code(current);
        let [_, condition, then, otherwise, next] = parts.as_slice() else { return None };
        if otherwise.kind != "'else'" || then.kind != "blockExpression" {
            return None;
        }
        chain.conditions.push(condition);
        chain.blocks.push(then);
        match next.kind.as_str() {
            "ifExpression" => current = next,
            "blockExpression" => {
                chain.blocks.push(next);
                return Some(chain);
            }
            _ => return None,
        }
    }
}

fn shared(chain: &Chain<'_>) -> Option<Found> {
    let branches: Vec<Vec<&SyntaxNode>> = chain.blocks.iter().map(|block| statements(block)).collect();
    let whole: Vec<String> = branches.iter().map(|branch| branch.iter().map(|s| text(s)).collect()).collect();
    if branches.iter().any(Vec::is_empty) || whole.iter().all(|branch| *branch == whole[0]) {
        return None;
    }
    let end = common(branches.iter().filter_map(|b| b.last().copied())).filter(|end| movable_after(end, chain, &branches));
    let start = || common(branches.iter().filter_map(|b| b.first().copied())).filter(|start| movable_before(start, chain));
    end.map(|end| Found::sure(end.span)).or_else(|| start().map(|start| Found::unsure(start.span)))
}

/// The first of `statements`, when every one of them is the same call.
fn common<'a>(mut statements: impl Iterator<Item = &'a SyntaxNode>) -> Option<&'a SyntaxNode> {
    let first = statements.next()?;
    statements.all(|other| same_call(first, other)).then_some(first)
}

/// Whether the last statement of each branch may stand once after the chain: it names nothing that a branch or a
/// condition binds, and nothing is held for the scope of a branch while it runs.
fn movable_after(end: &SyntaxNode, chain: &Chain<'_>, branches: &[Vec<&SyntaxNode>]) -> bool {
    let mut bound: BTreeSet<String> = branches.iter().flat_map(|branch| bound_names(branch)).collect();
    chain.conditions.iter().for_each(|condition| condition_bindings(condition, &mut bound));
    let guarded = branches.iter().flatten().any(|s| keeps_for_scope(s))
        || chain.conditions.iter().any(|c| binds_pattern(c) && calls_guard(c));
    !guarded && free_of(end, &bound)
}

/// Whether the first statement of each branch may stand once before the chain: no condition does anything, binds
/// anything or reads something that the statement names.
fn movable_before(start: &SyntaxNode, chain: &Chain<'_>) -> bool {
    let mut used = names(start);
    used.extend(receivers(start));
    chain.conditions.iter().all(|condition| {
        let mut read = names(condition);
        read.extend(receivers(condition));
        !has_effect(condition) && used.is_disjoint(&read)
    })
}

/// `self`, when the node mentions it.
fn receivers(node: &SyntaxNode) -> Option<String> {
    let mut all = Vec::new();
    leaves(node, &mut all);
    all.iter().any(|l| l.kind == "'self'").then(|| "self".to_owned())
}

/// Whether a condition calls, expands a macro, awaits, returns early or binds a pattern.
fn has_effect(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "macroInvocation" | "'await'" | "'?'" | "'let'")
        || node.children.iter().skip(1).any(|c| c.kind == "'('")
        || node.children.iter().any(has_effect)
}

fn binds_pattern(condition: &SyntaxNode) -> bool {
    condition.kind == "'let'" || condition.children.iter().any(binds_pattern)
}

/// Adds the names that the `let`s of an `if let` or of a let chain bind.
fn condition_bindings(node: &SyntaxNode, bound: &mut BTreeSet<String>) {
    if node.children.first().is_some_and(|c| c.kind == "'let'") {
        children(node, "pattern").for_each(|pattern| bound.extend(names(pattern)));
    }
    node.children.iter().for_each(|c| condition_bindings(c, bound));
}

/// Whether a statement is a `let` of a value that is there to be dropped at the end of its block.
fn keeps_for_scope(statement: &SyntaxNode) -> bool {
    let Some(declaration) = child(statement, "letStatement") else { return false };
    let underscored = child(declaration, "patternNoTopAlt").is_some_and(|p| names(p).iter().any(|n| n.starts_with('_')));
    underscored || children(declaration, "expression").any(calls_guard)
}

/// Whether something below `node` calls one of [`GUARD_CALLS`].
fn calls_guard(node: &SyntaxNode) -> bool {
    called(node).is_some_and(|name| GUARD_CALLS.contains(&name.as_str())) || node.children.iter().any(calls_guard)
}

/// The last name of what a call calls: the method, or the last segment of the path.
fn called(node: &SyntaxNode) -> Option<String> {
    let open = node.children.iter().position(|c| c.kind == "'('")?;
    let callee = node.children.get(open.checked_sub(1)?)?;
    let mut all = Vec::new();
    leaves(callee, &mut all);
    all.iter().rev().find(|l| l.kind == "NON_KEYWORD_IDENTIFIER").map(|l| text(l))
}

/// The statements of a block, comments left out.
fn statements(block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(list) = block.children.iter().find(|c| c.kind == "statements") else { return Vec::new() };
    code(list)
}

/// Two statements that are the same call written as a statement, with a semicolon.
fn same_call(a: &SyntaxNode, b: &SyntaxNode) -> bool {
    call_statement(a) && text(a) == text(b)
}

fn call_statement(statement: &SyntaxNode) -> bool {
    let kinds = |node: &SyntaxNode| node.children.iter().map(|c| c.kind.clone()).collect::<Vec<_>>();
    let Some(inner) = statement.children.first().filter(|_| statement.children.len() == 1) else { return false };
    inner.kind == "expressionStatement"
        && kinds(inner).last().is_some_and(|k| k == "';'")
        && inner.children.first().is_some_and(|e| text(e).contains('('))
}

/// The names a `let` statement of the branch declares.
fn bound_names(statements: &[&SyntaxNode]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for statement in statements {
        if let Some(declaration) = statement.children.first().filter(|c| c.kind == "letStatement") {
            let pattern: Vec<&SyntaxNode> = declaration.children.iter().skip(1).take_while(|c| c.kind != "'='" && c.kind != "';'").collect();
            pattern.iter().for_each(|part| found.extend(names(part)));
        }
    }
    found
}

fn names(node: &SyntaxNode) -> BTreeSet<String> {
    let mut all = Vec::new();
    leaves(node, &mut all);
    all.iter().filter(|l| l.kind == "NON_KEYWORD_IDENTIFIER").map(|l| text(l)).collect()
}

/// Whether the statement mentions none of the names, neither as code nor as `{name}` in a string.
fn free_of(statement: &SyntaxNode, taken: &BTreeSet<String>) -> bool {
    let mut all = Vec::new();
    leaves(statement, &mut all);
    let captured = all.iter().filter(|l| l.kind.ends_with("STRING_LITERAL")).any(|literal| {
        let written = text(literal);
        written.split('{').skip(1).any(|after| taken.iter().any(|name| after.strip_prefix(name.as_str()).is_some_and(|rest| rest.starts_with(['}', ':']))))
    });
    !captured && names(statement).is_disjoint(taken)
}
