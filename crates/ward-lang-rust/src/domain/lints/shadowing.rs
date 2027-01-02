//! A binding that takes the name of a binding already in scope and builds its value without that name. The names a
//! function binds are its parameters, its `let` patterns, its `match` arm patterns, the patterns of `for`, `if let`
//! and `while let`, and its closure parameters, each kept for the block that holds it.
//!
//! shortcut: only plain `name` patterns inside tuples, tuple structs, slices and `@` bindings count; the shorthand
//! fields of a struct pattern are not read; upgrade with the scopes when those are worth finding.
use super::Found;
use crate::domain::trees::{child, children, leaves, name, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A binding that takes the name of another binding in scope and does not read it.
pub(crate) fn shadow_unrelated(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "function_" {
        check_function(node, found);
    }
    node.children.iter().for_each(|c| visit(c, found));
}

fn check_function(function: &SyntaxNode, found: &mut Vec<Found>) {
    let mut known = Vec::new();
    let params = child(function, "functionParameters").into_iter().flat_map(|p| children(p, "functionParam"));
    for pattern in params.filter_map(|p| child(p, "functionParamPattern")).filter_map(|p| child(p, "pattern")) {
        bind(pattern, None, &mut known, found);
    }
    if let Some(body) = child(function, "blockExpression") {
        walk(body, &mut known, found);
    }
}

fn walk(node: &SyntaxNode, known: &mut Vec<String>, found: &mut Vec<Found>) {
    let kept = known.len();
    match node.kind.as_str() {
        "function_" => {}
        "letStatement" => let_statement(node, known, found),
        "matchExpression" => match_expression(node, known, found),
        "iteratorLoopExpression" => iterator_loop(node, known, found),
        "ifExpression" | "predicateLoopExpression" => conditional(node, known, found),
        "closureExpression" => closure(node, known, found),
        "blockExpression" => {
            node.children.iter().for_each(|c| walk(c, known, found));
            known.truncate(kept);
        }
        _ => node.children.iter().for_each(|c| walk(c, known, found)),
    }
    if matches!(node.kind.as_str(), "matchExpression" | "iteratorLoopExpression" | "closureExpression") {
        known.truncate(kept);
    }
}

/// The initializer is read before the pattern binds, and the names it binds inside blocks are gone after it.
fn let_statement(node: &SyntaxNode, known: &mut Vec<String>, found: &mut Vec<Found>) {
    let kept = known.len();
    let init = children(node, "expression").next();
    for part in node.children.iter().filter(|c| matches!(c.kind.as_str(), "expression" | "blockExpression")) {
        walk(part, known, found);
    }
    known.truncate(kept);
    if let Some(pattern) = child(node, "patternNoTopAlt") {
        bind(pattern, init, known, found);
    }
}

fn match_expression(node: &SyntaxNode, known: &mut Vec<String>, found: &mut Vec<Found>) {
    let scrutinee = child(node, "expression");
    scrutinee.into_iter().for_each(|s| walk(s, known, found));
    for arm in child(node, "matchArms").into_iter().flat_map(|arms| children(arms, "matchArm")) {
        let kept = known.len();
        if let Some(pattern) = child(arm, "pattern") {
            bind(pattern, scrutinee, known, found);
        }
        arm.children.iter().filter(|c| c.kind != "pattern").for_each(|c| walk(c, known, found));
        known.truncate(kept);
    }
}

fn iterator_loop(node: &SyntaxNode, known: &mut Vec<String>, found: &mut Vec<Found>) {
    let iterable = child(node, "expression");
    iterable.into_iter().for_each(|i| walk(i, known, found));
    if let Some(pattern) = child(node, "pattern") {
        bind(pattern, iterable, known, found);
    }
    children(node, "blockExpression").for_each(|b| walk(b, known, found));
}

/// An `if` or `while` whose condition binds with `let`: the names last through the first block only.
fn conditional(node: &SyntaxNode, known: &mut Vec<String>, found: &mut Vec<Found>) {
    let kept = known.len();
    let mut blocks = 0;
    for part in &node.children {
        match part.kind.as_str() {
            "expression" if blocks == 0 => condition(part, known, found),
            "blockExpression" => {
                walk(part, known, found);
                blocks += 1;
                known.truncate(kept);
            }
            _ => walk(part, known, found),
        }
    }
}

/// A condition of `let` tests joined by `&&`.
fn condition(node: &SyntaxNode, known: &mut Vec<String>, found: &mut Vec<Found>) {
    match node.children.as_slice() {
        [first, _, last] if first.kind == "expression" && last.kind == "expression" && text(&node.children[1]) == "&&" => {
            condition(first, known, found);
            condition(last, known, found);
        }
        [let_keyword, pattern, _, init] if let_keyword.kind == "'let'" && pattern.kind == "pattern" => {
            walk(init, known, found);
            bind(pattern, Some(init), known, found);
        }
        _ => walk(node, known, found),
    }
}

fn closure(node: &SyntaxNode, known: &mut Vec<String>, found: &mut Vec<Found>) {
    let params = child(node, "closureParameters").into_iter().flat_map(|p| children(p, "closureParam"));
    for pattern in params.filter_map(|p| child(p, "patternNoTopAlt")) {
        bind(pattern, None, known, found);
    }
    node.children.iter().filter(|c| c.kind != "closureParameters").for_each(|c| walk(c, known, found));
}

/// Checks and records each name a pattern binds; of alternatives `a | b` the first stands for all.
fn bind(pattern: &SyntaxNode, init: Option<&SyntaxNode>, known: &mut Vec<String>, found: &mut Vec<Found>) {
    let mut names = Vec::new();
    collect(pattern, &mut names);
    for identifier in &names {
        let spelled = name(identifier);
        let named_in_init = init.is_some_and(|i| mentions(i, &spelled));
        if known.contains(&spelled) && !named_in_init {
            found.push(Found::sure(identifier.span));
        }
    }
    known.extend(names.iter().map(|identifier| name(identifier)));
}

fn collect<'a>(pattern: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    if pattern.kind == "identifierPattern" {
        out.extend(child(pattern, "identifier").filter(|i| !name(i).starts_with(char::is_uppercase)));
    }
    let mut alternatives = 0;
    for part in &pattern.children {
        if part.kind == "patternNoTopAlt" && pattern.kind == "pattern" {
            alternatives += 1;
        }
        if alternatives <= 1 {
            collect(part, out);
        }
    }
}

/// Whether the text of `node` names the variable, in code or in a format string.
fn mentions(node: &SyntaxNode, spelled: &str) -> bool {
    let mut tokens = Vec::new();
    leaves(node, &mut tokens);
    tokens.iter().any(|t| text(t) == spelled || t.kind == "STRING_LITERAL" && text(t).contains(&format!("{{{spelled}")))
}
