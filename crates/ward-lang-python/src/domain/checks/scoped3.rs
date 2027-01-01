//! Loop targets, closures over them, module constants and redefined definitions.
use super::eager_key_lambdas::eager_key_lambdas;
use super::helpers::{decorator_names, spells, token_leaves};
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use crate::domain::places::Steps;
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, ReferenceAccess, ScopeKind};
use ward_analysis_engine::domain::check::{ScopeView, leaf_text, leaves, text, visits};

// ---- loop-variable ----

static NAME: Pattern = Pattern::new(|| java_pattern("^[A-Za-z_]\\w*$"));
static F_STRING: Pattern = Pattern::new(|| java_pattern("^(?i:f|rf|fr)[\"'][\\s\\S]*\\{"));

fn single_name(target: &SyntaxNode) -> Option<String> {
    let tokens = leaves(target);
    let [only] = tokens.as_slice() else {
        return None;
    };
    let word = text(only);
    NAME.is_match(&word).then_some(word)
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether an f-string holds `name` as a word of its own that is no attribute.
fn formats(token: &str, name: &str) -> bool {
    let alone = |(at, _): (usize, &str)| {
        !token[..at].ends_with(|c: char| is_word(c) || c == '.') && !token[at + name.len()..].starts_with(is_word)
    };
    F_STRING.is_match(token) && token.match_indices(name).any(alone)
}

fn uses(name: &str, nodes: &[&SyntaxNode]) -> bool {
    nodes
        .iter()
        .flat_map(|node| token_leaves(node))
        .map(leaf_text)
        .any(|token| token == name || formats(token, name))
}

/// Whether `node` reads `name`, not counting a lambda that takes `name` as its own parameter.
fn reads_name(node: &SyntaxNode, name: &str) -> bool {
    if node.kind == "lambdef" {
        let own = leaves(node)
            .into_iter()
            .map(text)
            .skip(1)
            .take_while(|token| token != ":")
            .any(|token| token == name);
        if own {
            return false;
        }
    }
    if node.children.is_empty() {
        let token = text(node);
        return token == name || formats(&token, name);
    }
    if node.children.iter().any(|child| child.kind == "comp_for") {
        return comprehension_reads(node, name);
    }
    let skipped = attribute_or_keyword_len(node);
    node.children
        .iter()
        .skip(skipped)
        .any(|child| reads_name(child, name))
}

/// Whether a comprehension reads `name` from the scope around it. Its first iterable is evaluated
/// there; the rest runs in a scope of its own, where the target of any `for` clause hides `name`.
fn comprehension_reads(node: &SyntaxNode, name: &str) -> bool {
    let Some(first) = node.children.iter().find(|child| child.kind == "comp_for") else {
        return false;
    };
    let outermost = first
        .children
        .iter()
        .skip_while(|child| !spells(child, "in"))
        .nth(1);
    if outermost.is_some_and(|iterable| reads_name(iterable, name)) {
        return true;
    }
    !clause_targets(first).contains(&name.to_owned())
        && node.children.iter().any(|child| reads_name(child, name))
}

/// The names the `for` clauses of a comprehension bind, through its chain of `comp_for`.
fn clause_targets(clause: &SyntaxNode) -> Vec<String> {
    let mut names: Vec<String> = clause
        .children
        .iter()
        .skip(1)
        .take_while(|child| !spells(child, "in"))
        .flat_map(|target| leaves(target))
        .map(text)
        .collect();
    for next in clause.children.iter().filter(|child| child.kind == "comp_iter") {
        for inner in next.children.iter().filter(|child| child.kind == "comp_for") {
            names.extend(clause_targets(inner));
        }
    }
    names
}

/// How many leading children of `node` name no variable: the attribute of a `.name` trailer
/// (`root.path`) or the keyword of an argument (`key=value`).
fn attribute_or_keyword_len(node: &SyntaxNode) -> usize {
    let second_is = |word: &str| node.children.get(1).is_some_and(|c| spells(c, word));
    match node.kind.as_str() {
        "trailer" if node.children.first().is_some_and(|c| spells(c, ".")) => 2,
        "argument" if second_is("=") => 2,
        _ => 0,
    }
}

fn loop_body(lp: &SyntaxNode) -> Vec<&SyntaxNode> {
    lp.children
        .iter()
        .filter(|child| child.kind == "block")
        .take(1)
        .collect()
}

fn iterable(lp: &SyntaxNode) -> Vec<&SyntaxNode> {
    let children = &lp.children;
    (2..children.len())
        .find(|&index| spells(&children[index - 1], "in"))
        .map_or_else(Vec::new, |index| vec![&children[index]])
}

fn bound_names(statement: &SyntaxNode) -> Vec<String> {
    let mut names = Vec::new();
    let mut previous = String::new();
    for leaf in leaves(statement) {
        let word = text(leaf);
        if NAME.is_match(&word) && ["import", ",", "as"].contains(&previous.as_str()) {
            names.push(word.clone());
        }
        previous = word;
    }
    names
}

fn imported_names(root: &SyntaxNode) -> Vec<String> {
    visits(root, &|kind| kind == "import_name" || kind == "import_from")
        .iter()
        .filter(|visit| {
            visit
                .ancestors
                .iter()
                .all(|node| node.kind != "funcdef" && node.kind != "classdef")
        })
        .flat_map(|visit| bound_names(visit.node))
        .collect()
}

/// A `for` target that has the given problem: `unused`, `overrides-iterator` or `shadows-import`.
pub fn loop_variable(problem: &str) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    if !["unused", "overrides-iterator", "shadows-import"].contains(&problem.as_str()) {
        return None;
    }
    Some(Box::new(move |root, _unit| {
        let imported = if problem == "shadows-import" { imported_names(root) } else { Vec::new() };
        visits(root, &|kind| kind == "for_stmt")
            .iter()
            .filter_map(|visit| {
                let target = &visit.node.children[1];
                let name = single_name(target)?;
                let reported = match problem.as_str() {
                    "unused" => !name.starts_with('_') && !uses(&name, &loop_body(visit.node)),
                    "overrides-iterator" => iterable(visit.node).iter().any(|n| reads_name(n, &name)),
                    _ => imported.contains(&name),
                };
                reported.then(|| Hit::at(target.span))
            })
            .collect()
    }))
}

// ---- loop-closure ----

fn within(outer: &Span, inner: &Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// A closure defined inside a `for` loop that reads the target of that loop, which the loop
/// rebinds. A function defined before the loop is not a closure of one iteration.
pub fn loop_closure(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = view.scopes_in(&BTreeSet::new());
    let loops: Vec<(Span, Span)> = visits(root, &|kind| kind == "for_stmt")
        .iter()
        .map(|visit| (visit.node.children[1].span, visit.node.span))
        .collect();
    let eager = eager_key_lambdas(root);
    let closure_in = |id: usize, target: &Span, whole: &Span| {
        scopes.scopes().iter().any(|scope| {
            scope.id == id
                && matches!(scope.kind, ScopeKind::Function | ScopeKind::Lambda)
                && within(whole, &scope.span)
                && target.end_offset() <= scope.span.start_offset()
                && !eager.iter().any(|lambda| lambda.start_offset() == scope.span.start_offset())
        })
    };
    scopes
        .references()
        .iter()
        .filter(|reference| {
            reference.resolved.as_ref().is_some_and(|binding| {
                reference.scope != binding.scope
                    && loops.iter().any(|(target, whole)| {
                        within(target, &binding.declaration)
                            && closure_in(reference.scope, target, whole)
                    })
            })
        })
        .map(|reference| Hit::with(reference.span, reference.name.clone()))
        .collect()
}

// ---- module-constant-name ----

static CONSTANT: Pattern = Pattern::new(|| java_pattern("^(?:[A-Z_][A-Z0-9_]*|__.*__)$"));
static LITERAL: Pattern = Pattern::new(|| {
    java_pattern("(?s)^(?:\\d[\\w.+-]*|\\.\\d\\w*|[rRbBuU]{0,2}['\"].*|True|False|None|[-+()])$")
});

fn last_assignment(tokens: &[String]) -> Option<usize> {
    let mut depth = 0_i32;
    let mut last = None;
    for (index, token) in tokens.iter().enumerate() {
        match token.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            "=" if depth == 0 => last = Some(index),
            _ => {}
        }
    }
    last
}

fn value_is_literal(assignment: &SyntaxNode) -> bool {
    let tokens: Vec<String> = leaves(assignment).into_iter().map(text).collect();
    last_assignment(&tokens).is_some_and(|assign| {
        let value = &tokens[assign + 1..];
        !value.is_empty() && value.iter().all(|token| LITERAL.is_whole_match(token))
    })
}

// shortcut: only a literal counts as a constant, so a value pylint infers to a constant through a
// name or a call is not checked; upgrade when the check can read inferred constant values.
fn assigns_literal(statements: &[&SyntaxNode], binding: &Binding) -> bool {
    let offset = binding.declaration.start_offset();
    // The statements stand in source order and none is inside another.
    let after = statements.partition_point(|statement| statement.span.start_offset() <= offset);
    statements[..after]
        .last()
        .is_some_and(|statement| offset < statement.span.end_offset() && value_is_literal(statement))
}

fn expression_statements(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == "expr_stmt").iter().map(|visit| visit.node).collect()
}

/// The names an Alembic migration module must define for Alembic to read them.
const MIGRATION_NAMES: [&str; 4] = ["revision", "down_revision", "branch_labels", "depends_on"];

/// Whether the module is a migration script, which defines both `upgrade` and `downgrade`.
fn is_migration(module: &[Binding]) -> bool {
    ["upgrade", "downgrade"]
        .iter()
        .all(|name| module.iter().any(|binding| binding.kind == BindingKind::Function && binding.name == *name))
}

/// A module variable that is assigned one literal and is not named like a constant.
pub fn module_constant_name(root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    let scopes = view.scopes();
    // the settings of a Sphinx configuration have lowercase names that Sphinx fixes
    if unit.path().ends_with(".conf.py") || unit.path().rsplit('/').next() == Some("conf.py") {
        return Vec::new();
    }
    let migration = is_migration(&scopes.module().bindings);
    let assignments = OnceCell::new();
    let mut found: Vec<Hit> = scopes
        .module()
        .bindings
        .iter()
        .filter(|binding| {
            binding.kind == BindingKind::Variable
                && !(migration && MIGRATION_NAMES.contains(&binding.name.as_str()))
                && !CONSTANT.is_whole_match(&binding.name)
                && scopes
                    .uses_of(binding)
                    .iter()
                    .filter(|usage| usage.access == ReferenceAccess::Write)
                    .count()
                    == 1
                    && assigns_literal(assignments.get_or_init(|| expression_statements(root)), binding)
        })
        .map(|binding| Hit::with(binding.declaration, binding.name.clone()))
        .collect();
    found.sort_by_key(|hit| hit.span.start_offset());
    found
}

// ---- redefinition ----

fn covers(node: &SyntaxNode, place: &Span) -> bool {
    within(&node.span, place)
}

fn end_of(statement: &SyntaxNode, index: usize) -> usize {
    statement
        .children
        .get(index + 1)
        .map_or(statement.span.end_offset(), |next| next.span.start_offset())
}

fn alternatives(statement: &SyntaxNode) -> Vec<(usize, usize)> {
    let mut blocks = Vec::new();
    let mut handler = false;
    for (index, part) in statement.children.iter().enumerate() {
        handler |= part.kind == "except_clause";
        if part.kind == "block" {
            if statement.kind == "if_stmt" || blocks.is_empty() || handler {
                blocks.push((part.span.start_offset(), end_of(statement, index)));
            }
            handler = false;
        }
    }
    blocks
}

fn block_of(blocks: &[(usize, usize)], place: &Span) -> Option<usize> {
    blocks
        .iter()
        .position(|&(start, end)| start <= place.start_offset() && place.end_offset() <= end)
}

/// Whether the two places lie in different branches of one `if` or `try` statement.
fn exclusive(node: &SyntaxNode, first: &Span, second: &Span) -> bool {
    if node.kind == "if_stmt" || node.kind == "try_stmt" {
        let blocks = alternatives(node);
        let (one, other) = (block_of(&blocks, first), block_of(&blocks, second));
        if one.is_some() && other.is_some() && one != other {
            return true;
        }
    }
    node.children
        .iter()
        .filter(|child| covers(child, first) && covers(child, second))
        .any(|child| exclusive(child, first, second))
}

fn is_definition(binding: &Binding) -> bool {
    matches!(
        binding.kind,
        BindingKind::Function | BindingKind::Class | BindingKind::Import
    )
}

fn submodule(previous: &Binding, current: &Binding) -> bool {
    previous.kind == BindingKind::Import
        && current.kind == BindingKind::Import
        && current
            .origin
            .as_ref()
            .is_some_and(|origin| origin.specifier.starts_with(&format!("{}.", current.name)))
}

/// `import pkg` after `import pkg.sub`: the second import adds nothing, and `reimported` reports it
/// as the duplicate, so it is not also a redefinition.
fn plain_import_after_submodule(previous: &Binding, current: &Binding) -> bool {
    previous.kind == BindingKind::Import
        && current.kind == BindingKind::Import
        && previous.name == current.name
        && previous.origin.as_ref().is_some_and(|origin| origin.specifier.starts_with(&format!("{}.", current.name)))
        && current.origin.as_ref().is_some_and(|origin| origin.specifier == current.name)
}

/// The offsets where the names of the functions that have a named decorator start.
fn decorated_names(node: &SyntaxNode, steps: &Steps, names: &mut HashSet<usize>) {
    steps.add(1);
    if node.kind == "decorated" && !decorator_names(node).is_empty() {
        let functions = node.children.iter().filter(|child| child.kind == "funcdef");
        names.extend(functions.filter_map(|f| token_leaves(f).nth(1)).map(|name| name.span.start_offset()));
    }
    for child in &node.children {
        decorated_names(child, steps, names);
    }
}

/// A decorated function may be kept by its decorator (`@overload` stubs, `@bindings.add(..)`
/// registrations), so the next definition of its name does not replace an unused one.
struct Decorated<'a> {
    root: &'a SyntaxNode,
    steps: &'a Steps,
    names: OnceCell<HashSet<usize>>,
}

impl Decorated<'_> {
    fn holds(&self, previous: &Binding) -> bool {
        let names = || {
            let mut found = HashSet::new();
            decorated_names(self.root, self.steps, &mut found);
            found
        };
        previous.kind == BindingKind::Function
            && self.names.get_or_init(names).contains(&previous.declaration.start_offset())
    }
}

fn used_between(view: &ScopeView, previous: &Binding, current: &Binding) -> bool {
    view.scopes().uses_of(previous).iter().any(|usage| {
        usage.span.start_offset() >= previous.declaration.end_offset()
            && usage.span.start_offset() < current.declaration.start_offset()
    })
}

/// A function, class or import that replaces an earlier one that nothing used.
pub fn redefinition(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    redefinitions(root, view, &Steps::default())
}

/// The finder, counting its work.
pub fn redefinitions(root: &SyntaxNode, view: &ScopeView, steps: &Steps) -> Vec<Hit> {
    let decorated = Decorated { root, steps, names: OnceCell::new() };
    let mut found = Vec::new();
    for scope in view.scopes().scopes().iter().filter(|scope| !scope.open) {
        // The last definition of each name so far.
        let mut defined: HashMap<&str, &Binding> = HashMap::new();
        for current in &scope.bindings {
            steps.add(1);
            if !is_definition(current) {
                continue;
            }
            let Some(previous) = defined.insert(&current.name, current) else {
                continue;
            };
            if current.name != "_"
                && !submodule(previous, current)
                && !plain_import_after_submodule(previous, current)
                && !exclusive(root, &previous.declaration, &current.declaration)
                && !decorated.holds(previous)
                && !used_between(view, previous, current)
            {
                found.push(Hit::with(current.declaration, current.name.clone()));
            }
        }
    }
    found.sort_by_key(|hit| hit.span.start_offset());
    found
}
