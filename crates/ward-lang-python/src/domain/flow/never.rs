//! Finds the functions of a file that no annotation marks and whose calls still never return.

use super::super::syntax::{children, first_of_kind, first_text, leaves, text, words};
use super::declarations::has_star_import;
use super::facts::{FileFacts, is_no_return, returns_no_return, swallows};
use super::params::Parameters;
use super::syntax::{child, is_always_true, is_catch_all};
use std::collections::{HashMap, HashSet, VecDeque};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The nodes between the file and its top-level statements.
const TOP_LEVEL: [&str; 4] = ["file_input", "stmt", "compound_stmt", "simple_stmts"];
const ASYNC: [&str; 2] = ["async_stmt", "async_funcdef"];
const SCOPES: [&str; 3] = ["funcdef", "classdef", "lambdef"];
/// Context managers of a test that swallow the exception they expect.
const EXPECTING: [&str; 3] = ["raises", "assertRaises", "assertRaisesRegex"];

/// A top-level function that may turn out never to return.
struct Candidate<'t> {
    name: String,
    block: &'t SyntaxNode,
    awaited: bool,
    shadowed: HashSet<String>,
}

/// Adds the inferred functions of `tree` to the facts: the least set in which every function ends
/// each path by raising, exiting or calling a member, so functions that only call each other stay out.
pub fn infer(tree: &SyntaxNode, facts: &mut FileFacts) {
    let candidates = candidates(tree);
    let callers = callers(&candidates);
    let mut queue: VecDeque<usize> = (0..candidates.len()).collect();
    while let Some(index) = queue.pop_front() {
        let candidate = &candidates[index];
        if known(candidate, facts) || returns_in(candidate, facts) {
            continue;
        }
        let names = if candidate.awaited {
            &mut facts.never.awaited
        } else {
            &mut facts.never.local
        };
        names.insert(candidate.name.clone());
        queue.extend(callers.get(candidate.name.as_str()).into_iter().flatten());
    }
    facts.never.shadowed.clear();
}

fn known(candidate: &Candidate<'_>, facts: &FileFacts) -> bool {
    facts.never.local.contains(&candidate.name) || facts.never.awaited.contains(&candidate.name)
}

fn returns_in(candidate: &Candidate<'_>, facts: &mut FileFacts) -> bool {
    facts.never.shadowed.clone_from(&candidate.shadowed);
    block_completes(candidate.block, facts) || reaches_return(candidate.block, facts)
}

/// For each candidate name, the candidates whose body calls it.
fn callers<'c>(candidates: &'c [Candidate<'_>]) -> HashMap<&'c str, Vec<usize>> {
    let mut callers: HashMap<&str, Vec<usize>> = candidates
        .iter()
        .map(|candidate| (candidate.name.as_str(), Vec::new()))
        .collect();
    for (index, candidate) in candidates.iter().enumerate() {
        let all = words(candidate.block);
        let called: HashSet<&String> = all
            .windows(2)
            .filter(|pair| pair[1] == "(")
            .map(|pair| &pair[0])
            .collect();
        for name in called {
            if let Some(found) = callers.get_mut(name.as_str()) {
                found.push(index);
            }
        }
    }
    callers
}

/// The undecorated top-level functions that are bound once and are no generators.
fn candidates(tree: &SyntaxNode) -> Vec<Candidate<'_>> {
    if has_star_import(tree) {
        return Vec::new();
    }
    let mut found = Vec::new();
    collect_functions(tree, false, &mut found);
    if found.is_empty() {
        return Vec::new();
    }
    let bound = scope_bindings(tree);
    let mut declared = HashSet::new();
    collect_declared(tree, &mut declared);
    found
        .into_iter()
        .filter_map(|(function, awaited)| candidate(function, awaited))
        .filter(|c| bound.get(&c.name) == Some(&1) && !declared.contains(&c.name))
        .collect()
}

fn collect_functions<'t>(node: &'t SyntaxNode, awaited: bool, found: &mut Vec<(&'t SyntaxNode, bool)>) {
    if node.kind == "funcdef" {
        found.push((node, awaited));
        return;
    }
    let is_async = ASYNC.contains(&node.kind.as_str());
    if is_async || TOP_LEVEL.contains(&node.kind.as_str()) {
        for part in &node.children {
            collect_functions(part, awaited || is_async, found);
        }
    }
}

fn candidate(function: &SyntaxNode, awaited: bool) -> Option<Candidate<'_>> {
    let block = child(function, "block")?;
    if has_yield(block) {
        return None;
    }
    Some(Candidate {
        name: first_text(child(function, "name")?),
        block,
        awaited,
        shadowed: function_bindings(function),
    })
}

/// Whether the scope itself has a `yield`, which makes it a generator even where nothing reaches it.
fn has_yield(node: &SyntaxNode) -> bool {
    !SCOPES.contains(&node.kind.as_str()) && (text(node) == "yield" || node.children.iter().any(has_yield))
}

/// Whether a `return` of the scope itself can run: one after a statement that never ends cannot,
/// nor can one whose value is a call that never returns.
fn reaches_return(node: &SyntaxNode, facts: &FileFacts) -> bool {
    match node.kind.as_str() {
        "return_stmt" => !returns_no_return(node, facts),
        "block" => {
            for statement in leaves(node) {
                if reaches_return(statement, facts) {
                    return true;
                }
                if !completes(statement, facts) {
                    return false;
                }
            }
            false
        }
        kind => !SCOPES.contains(&kind) && node.children.iter().any(|part| reaches_return(part, facts)),
    }
}

/// The names the parameters and the body of a function bind, which hide those of the file.
#[must_use]
pub fn function_bindings(function: &SyntaxNode) -> HashSet<String> {
    let mut names: HashSet<String> = child(function, "block")
        .map(|block| scope_bindings(block).into_keys().collect())
        .unwrap_or_default();
    let parameters = Parameters::of(function, &[], &HashSet::new());
    names.extend(parameters.accesses.into_iter().map(|access| access.name.into()));
    names
}

/// How many statements of this scope bind each name; nested bodies are their own scopes.
fn scope_bindings(scope: &SyntaxNode) -> HashMap<String, usize> {
    let mut bound = HashMap::new();
    collect_bindings(scope, &mut bound);
    bound
}

fn collect_bindings(node: &SyntaxNode, bound: &mut HashMap<String, usize>) {
    for name in targets(node).into_iter().flat_map(identifiers) {
        *bound.entry(name).or_insert(0) += 1;
    }
    if node.kind == "funcdef" || node.kind == "classdef" {
        return;
    }
    for part in &node.children {
        collect_bindings(part, bound);
    }
}

/// The parts of a statement that hold the names it binds or unbinds.
fn targets(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let parts = &node.children;
    let all = || parts.iter().collect();
    match node.kind.as_str() {
        "funcdef" | "classdef" => children(node, "name"),
        "expr_stmt" => parts[..parts.len().saturating_sub(1)].iter().collect(),
        "for_stmt" | "sync_comp_for" => children(node, "exprlist"),
        "with_item" | "except_clause" => after_as(node),
        "namedexpr_test" if parts.len() > 1 => parts[..1].iter().collect(),
        "del_stmt" | "import_name" | "import_from" | "global_stmt" | "nonlocal_stmt" | "patterns" => all(),
        _ => Vec::new(),
    }
}

fn after_as(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .skip_while(|part| text(part) != "as")
        .skip(1)
        .collect()
}

/// The names written under `node`, leaving out attributes, subscripts and arguments.
fn identifiers(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    collect_identifiers(node, &mut found);
    found
}

fn collect_identifiers(node: &SyntaxNode, found: &mut Vec<String>) {
    if node.kind == "trailer" {
        return;
    }
    if node.kind == "NAME" {
        found.push(text(node).to_owned());
    }
    for part in &node.children {
        collect_identifiers(part, found);
    }
}

/// The names any scope of the file declares `global`, so that it may rebind them.
fn collect_declared(node: &SyntaxNode, declared: &mut HashSet<String>) {
    if node.kind == "global_stmt" {
        declared.extend(identifiers(node));
    }
    for part in &node.children {
        collect_declared(part, declared);
    }
}

/// Whether running the block can go on past its end; [`reaches_return`] looks at each `return`.
fn block_completes(block: &SyntaxNode, facts: &FileFacts) -> bool {
    leaves(block).into_iter().all(|statement| completes(statement, facts))
}

fn completes(statement: &SyntaxNode, facts: &FileFacts) -> bool {
    match statement.kind.as_str() {
        "raise_stmt" | "return_stmt" => false,
        "if_stmt" => if_completes(statement, facts),
        "while_stmt" => while_completes(statement, facts),
        "for_stmt" => for_completes(statement, facts),
        "try_stmt" => try_completes(statement, facts),
        "with_stmt" => with_completes(statement, facts),
        "match_stmt" => match_completes(statement, facts),
        _ => !is_no_return(statement, facts),
    }
}

fn if_completes(statement: &SyntaxNode, facts: &FileFacts) -> bool {
    let blocks = children(statement, "block");
    let has_else = blocks.len() > children(statement, "namedexpr_test").len();
    !has_else || blocks.into_iter().any(|block| block_completes(block, facts))
}

fn while_completes(statement: &SyntaxNode, facts: &FileFacts) -> bool {
    let blocks = children(statement, "block");
    let forever = child(statement, "namedexpr_test").is_some_and(is_always_true);
    blocks.first().is_some_and(|body| has_break(body))
        || !forever && blocks.get(1).is_none_or(|last| block_completes(last, facts))
}

fn for_completes(statement: &SyntaxNode, facts: &FileFacts) -> bool {
    let blocks = children(statement, "block");
    blocks.first().is_some_and(|body| has_break(body))
        || blocks.get(1).is_none_or(|last| block_completes(last, facts))
}

/// Whether the node holds a `break` of the loop around it.
fn has_break(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "break_stmt" => true,
        "funcdef" | "classdef" => false,
        "for_stmt" | "while_stmt" => children(node, "block").get(1).is_some_and(|last| has_break(last)),
        _ => node.children.iter().any(has_break),
    }
}

/// A handler may catch what the body raises, so every handler has to end the function too.
fn try_completes(statement: &SyntaxNode, facts: &FileFacts) -> bool {
    let blocks = children(statement, "block");
    let handlers = children(statement, "except_clause").len();
    let has_finally = statement.children.iter().any(|part| text(part) == "finally");
    let (finally, blocks) = match blocks.split_last() {
        Some((last, rest)) if has_finally => (Some(*last), rest),
        _ => (None, blocks.as_slice()),
    };
    if finally.is_some_and(|block| !block_completes(block, facts)) {
        return false;
    }
    let mut done = blocks.iter().map(|block| block_completes(block, facts));
    let body = done.next().unwrap_or(true);
    let caught = done.by_ref().take(handlers).fold(false, |any, one| any | one);
    let otherwise = done.next().unwrap_or(true);
    body && otherwise || caught
}

fn with_completes(statement: &SyntaxNode, facts: &FileFacts) -> bool {
    let swallowed = children(statement, "with_item")
        .into_iter()
        .any(|item| swallows(item, &facts.never.imports) || expects_an_error(item));
    swallowed || child(statement, "block").is_none_or(|block| block_completes(block, facts))
}

fn expects_an_error(item: &SyntaxNode) -> bool {
    words(item)
        .windows(2)
        .any(|pair| pair[1] == "(" && EXPECTING.contains(&pair[0].as_str()))
}

fn match_completes(statement: &SyntaxNode, facts: &FileFacts) -> bool {
    let cases = children(statement, "case_block");
    !cases.iter().any(|case| is_catch_all(case))
        || cases
            .into_iter()
            .filter_map(|case| first_of_kind(case, "block"))
            .any(|block| block_completes(block, facts))
}
