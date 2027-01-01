//! Variables read before a function assigns them, on every path or on some.
use super::bodies::own_scope;
use super::helpers::{bare_name, binding_targets, binding_value, is_token, spells};
use super::returns::statement_leaves;
use super::support::Hit;
use crate::domain::syntax::unwrap;
use crate::domain::flow::{Aliases, always_runs, import_aliases, is_always_true, is_catch_all, may_throw, swallows};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, Span, SyntaxNode, VariableAccess,
};
use ward_analysis_engine::domain::check::{FlowView, SharedWork, leaves, spaced_text, text, visits};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    NeverBound,
    PossiblyUnbound,
    LoopVariable,
}

/// The names that are bound on every path, on some path, and by a plain assignment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct State {
    must: BTreeSet<String>,
    may: BTreeSet<String>,
    plain: BTreeSet<String>,
}

impl State {
    fn problem_of(&self, name: &str) -> Option<Problem> {
        if !self.may.contains(name) {
            Some(Problem::NeverBound)
        } else if self.must.contains(name) {
            None
        } else if self.plain.contains(name) {
            Some(Problem::PossiblyUnbound)
        } else {
            Some(Problem::LoopVariable)
        }
    }

    fn apply(&mut self, access: &VariableAccess, loop_targets: &HashSet<Span>) {
        let name = &access.name;
        match access.kind {
            AccessKind::Write | AccessKind::Parameter => {
                self.must.insert(name.to_string());
                self.may.insert(name.to_string());
                if loop_targets.contains(&access.span) {
                    self.plain.remove(name.as_str());
                } else {
                    self.plain.insert(name.to_string());
                }
            }
            AccessKind::Declare => {
                self.must.remove(name.as_str());
                self.may.remove(name.as_str());
                self.plain.remove(name.as_str());
            }
            AccessKind::Read | AccessKind::Capture => {}
        }
    }

    /// Joins `exit` into `self`; whether anything changed.
    fn join(&mut self, exit: &State) -> bool {
        let must: BTreeSet<String> = self.must.intersection(&exit.must).cloned().collect();
        let may: BTreeSet<String> = self.may.union(&exit.may).cloned().collect();
        let plain: BTreeSet<String> = self.plain.union(&exit.plain).cloned().collect();
        let next = Self { must, may, plain };
        let changed = next != *self;
        *self = next;
        changed
    }
}

fn exit_state(block: &BasicBlock, start: &State, loop_targets: &HashSet<Span>) -> State {
    let mut exit = start.clone();
    for access in &block.accesses {
        exit.apply(access, loop_targets);
    }
    exit
}

fn solve(graph: &ControlFlowGraph, loop_targets: &HashSet<Span>) -> Vec<Option<State>> {
    let mut entry: Vec<Option<State>> = vec![None; graph.blocks().len()];
    entry[graph.entry()] = Some(State::default());
    let mut changed = true;
    while changed {
        changed = false;
        for block in graph.blocks() {
            let Some(start) = entry[block.id].clone() else {
                continue;
            };
            let exit = exit_state(block, &start, loop_targets);
            for edge in &block.successors {
                changed |= match &mut entry[edge.target] {
                    Some(current) => current.join(&exit),
                    slot @ None => {
                        *slot = Some(exit.clone());
                        true
                    }
                };
            }
        }
    }
    entry
}

fn local_names(graph: &ControlFlowGraph) -> HashSet<&str> {
    graph
        .blocks()
        .iter()
        .flat_map(|block| &block.accesses)
        .filter(|access| !matches!(access.kind, AccessKind::Read | AccessKind::Capture))
        .map(|access| access.name.as_str())
        .collect()
}

/// The names every module starts with, which its code reads before it assigns them.
const MODULE_GLOBALS: [&str; 10] = [
    "__doc__",
    "__name__",
    "__file__",
    "__package__",
    "__spec__",
    "__loader__",
    "__path__",
    "__cached__",
    "__builtins__",
    "__annotations__",
];

/// The reads of a block that have a problem, each with it.
fn reads(
    block: &BasicBlock,
    start: &State,
    locals: &HashSet<&str>,
    outer: &HashSet<&str>,
    loop_targets: &HashSet<Span>,
) -> Vec<(Problem, Hit)> {
    let mut state = start.clone();
    let mut found = Vec::new();
    for access in &block.accesses {
        if access.kind == AccessKind::Read
            && locals.contains(access.name.as_str())
            && !outer.contains(access.name.as_str())
            && let Some(problem) = state.problem_of(&access.name)
        {
            found.push((problem, Hit::with(access.span, access.name.clone())));
        }
        state.apply(access, loop_targets);
    }
    found
}

fn collect_names<'t>(node: &'t SyntaxNode, names: &mut Vec<&'t SyntaxNode>) {
    if node.kind == "name" {
        names.push(node);
    } else if !matches!(node.kind.as_str(), "trailer" | "funcdef" | "classdef") {
        for child in &node.children {
            collect_names(child, names);
        }
    }
}

/// The names that hold a non-empty literal wherever the file assigns them: every write of the name
/// is `name = [..]` (or a tuple, set or dict) with an element, so a loop over the name runs.
/// shortcut: a later `.clear()` or `.remove()` is not followed, upgrade when a report shows one.
fn filled_names(root: &SyntaxNode, flow: &FlowView) -> HashSet<String> {
    let mut literal: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for visit in visits(root, &|kind| kind == "expr_stmt") {
        let statement = visit.node;
        if always_runs(binding_value(statement)) {
            for name in binding_targets(statement).into_iter().filter_map(bare_name) {
                *literal.entry(name).or_default() += 1;
            }
        }
    }
    let mut writes: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for access in flow.graphs.iter().flat_map(|g| g.blocks()).flat_map(|b| &b.accesses) {
        if !matches!(access.kind, AccessKind::Read | AccessKind::Capture) {
            *writes.entry(access.name.as_str()).or_default() += 1;
        }
    }
    literal
        .into_iter()
        .filter(|(name, count)| writes.get(name.as_str()) == Some(count))
        .map(|(name, _)| name)
        .collect()
}

/// The targets of the `for` loops that may run zero times.
fn unsafe_targets(root: &SyntaxNode, literal: &HashSet<String>) -> HashSet<Span> {
    let mut spans = HashSet::new();
    for visit in visits(root, &|kind| kind == "for_stmt") {
        let parts = &visit.node.children;
        let target = parts.iter().find(|part| part.kind == "exprlist");
        let iterable = parts.iter().find(|part| part.kind == "testlist_star_expr");
        let (Some(target), Some(iterable)) = (target, iterable) else {
            continue;
        };
        if always_runs(iterable) || literal.contains(text(iterable).trim()) {
            continue;
        }
        let mut names = Vec::new();
        collect_names(target, &mut names);
        spans.extend(names.into_iter().map(|name| name.span));
    }
    spans
}

fn contains(outer: &Span, inner: &Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

fn offsets(span: &Span) -> (usize, usize) {
    (span.start_offset(), span.end_offset())
}

/// For a class body, the names its enclosing bodies bind: a read that is not bound yet in the
/// class resolves to them, so `Name = Name` re-exports an outer name instead of failing.
fn enclosing_names<'g>(
    graph: &ControlFlowGraph,
    graphs: &'g [ControlFlowGraph],
    classes: &HashSet<(usize, usize)>,
) -> HashSet<&'g str> {
    let is_class = classes.contains(&offsets(&graph.span()));
    if !is_class {
        return HashSet::new();
    }
    graphs
        .iter()
        .filter(|g| g.span() != graph.span() && contains(&g.span(), &graph.span()))
        .flat_map(local_names)
        .collect()
}

/// The `for` loops over a name that holds a non-empty literal, with the names they bind.
fn filled_for_loops(root: &SyntaxNode, literal: &HashSet<String>) -> Vec<EnteredLoop> {
    visits(root, &|kind| kind == "for_stmt")
        .into_iter()
        .filter_map(|visit| {
            let parts = &visit.node.children;
            let target = parts.iter().find(|part| part.kind == "exprlist")?;
            let iterable = parts.iter().find(|part| part.kind == "testlist_star_expr")?;
            literal.contains(text(iterable).trim()).then_some(())?;
            let mut names = Vec::new();
            collect_names(target, &mut names);
            Some(EnteredLoop { span: visit.node.span, names: names.into_iter().map(text).collect() })
        })
        .collect()
}

/// A `while` loop whose first test certainly holds, because the statement just before it assigned a
/// literal that makes it true (`token = True` then `while token is not None`), with the names its
/// body assigns. The body runs at least once, so those names are bound after the loop.
struct EnteredLoop {
    span: Span,
    names: BTreeSet<String>,
}

fn holds_for(condition: &str, name: &str) -> bool {
    [name.to_owned(), format!("{name}isnotNone"), format!("{name}!=None")].iter().any(|form| form == condition)
}

fn truthy_literal(value: &str) -> bool {
    matches!(value, "True") || value.parse::<f64>().is_ok_and(|number| number != 0.0)
}

fn entered_loops(root: &SyntaxNode, literal: &HashSet<String>) -> Vec<EnteredLoop> {
    let mut found = filled_for_loops(root, literal);
    for visit in visits(root, &|kind| kind == "while_stmt") {
        let Some(block) = visit.ancestors.iter().rev().find(|a| a.kind == "block" || a.kind == "file_input") else { continue };
        let siblings = statement_leaves(block);
        let Some(at) = siblings.iter().position(|s| std::ptr::eq(*s, visit.node)) else { continue };
        let Some(condition) = visit.node.children.iter().find(|c| c.kind == "namedexpr_test").map(text) else { continue };
        let assigned = at.checked_sub(1).and_then(|before| siblings.get(before)).filter(|s| s.kind == "expr_stmt");
        let seeded = assigned.is_some_and(|statement| {
            binding_targets(statement).into_iter().filter_map(bare_name).any(|name| {
                holds_for(&condition, &name) && statement.children.last().is_some_and(|value| truthy_literal(&text(value)))
            })
        });
        let body = visit.node.children.iter().find(|c| c.kind == "block");
        if !seeded || body.is_none_or(|b| text(b).contains("break")) {
            continue;
        }
        let names = body
            .map(|b| own_scope(b, &["expr_stmt"]))
            .unwrap_or_default()
            .into_iter()
            .flat_map(binding_targets)
            .filter_map(bare_name)
            .collect();
        found.push(EnteredLoop { span: visit.node.span, names });
    }
    found
}

/// The places after a `try` with a `finally`, with the names it binds whenever the code after it
/// runs. The control-flow graph keeps one copy of the `finally`, which a `return` in a handler also
/// enters, so the code after the `try` seems reachable with the body half done. It is reached only
/// when the body completed or a handler fell through.
struct CompletedTry {
    from: usize,
    to: usize,
    names: BTreeSet<String>,
}

const LEAVES: [&str; 4] = ["return_stmt", "raise_stmt", "continue_stmt", "break_stmt"];

fn target_names(target: &SyntaxNode) -> Vec<String> {
    let words = leaves(target);
    let plain = words
        .iter()
        .all(|leaf| leaf.kind == "NAME" || ["(", ")", "[", "]", ","].contains(&text(leaf).as_str()));
    if plain {
        words.into_iter().filter(|leaf| leaf.kind == "NAME").map(text).collect()
    } else {
        Vec::new()
    }
}

/// The names a block binds whenever it completes: its own assignments, those of a `with` body and
/// of a loop that runs, and those every branch of an `if` with an `else`, of a `match` with a catch-all case or of a `try`
/// binds (a branch that leaves the block binds nothing the code after it could read, so it does not
/// count).
fn assigned_directly(block: &SyntaxNode) -> BTreeSet<String> {
    assigned_by(&statement_leaves(block))
}

fn assigned_by(statements: &[&SyntaxNode]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for &statement in statements {
        match statement.kind.as_str() {
            "expr_stmt" => names.extend(binding_targets(statement).into_iter().flat_map(target_names)),
            "with_stmt" => names.extend(statement.children.iter().filter(|c| c.kind == "block").flat_map(assigned_directly)),
            "if_stmt" => names.extend(bound_by_every_branch(statement)),
            "try_stmt" => names.extend(bound_by_try(statement)),
            "match_stmt" => names.extend(bound_by_every_case(statement)),
            "for_stmt" | "while_stmt" => names.extend(bound_by_loop(statement)),
            _ => {}
        }
    }
    names
}

/// The names a loop has bound when the code after it runs: those its body assigns before anything
/// can `break` or `continue`, when the loop certainly runs or an `else` covers the empty case.
fn bound_by_loop(statement: &SyntaxNode) -> BTreeSet<String> {
    let blocks: Vec<&SyntaxNode> = statement.children.iter().filter(|c| c.kind == "block").collect();
    let runs = match statement.kind.as_str() {
        "for_stmt" => statement.children.iter().any(|c| c.kind == "testlist_star_expr" && always_runs(c)),
        _ => statement.children.get(1).is_some_and(is_always_true),
    };
    let otherwise = blocks.get(1).copied();
    if !runs && otherwise.is_none() {
        return BTreeSet::new();
    }
    let jumps = |s: &&SyntaxNode| !visits(s, &|kind| kind == "break_stmt" || kind == "continue_stmt").is_empty();
    let body = blocks.first().map(|block| statement_leaves(block)).unwrap_or_default();
    let mut names = assigned_by(&body[..body.iter().position(jumps).unwrap_or(body.len())]);
    if let Some(block) = otherwise.filter(|block| !runs && !leaves_block(block)) {
        let bound = assigned_directly(block);
        names.retain(|name| bound.contains(name));
    }
    names
}

/// The names bound inside a `with` block that can raise into a context manager that swallows it,
/// with the place of the `with`.
fn swallowed_bindings(root: &SyntaxNode, imports: &Aliases) -> Vec<(Span, BTreeSet<String>)> {
    visits(root, &|kind| kind == "with_stmt")
        .into_iter()
        .filter(|visit| visit.node.children.iter().any(|c| c.kind == "with_item" && swallows(c, imports)))
        .filter_map(|visit| {
            let block = visit.node.children.iter().find(|c| c.kind == "block").filter(|b| may_throw(b))?;
            Some((visit.node.span, assigned_directly(block)))
        })
        .collect()
}

fn leaves_block(block: &SyntaxNode) -> bool {
    statement_leaves(block).last().is_some_and(|last| LEAVES.contains(&last.kind.as_str()))
}

fn bound_by_every_branch(statement: &SyntaxNode) -> BTreeSet<String> {
    let has_else = has_word(statement, "else");
    if !has_else {
        return BTreeSet::new();
    }
    in_all(statement.children.iter().filter(|c| c.kind == "block"))
}

/// The names every one of the blocks that completes binds.
fn in_all<'t>(blocks: impl Iterator<Item = &'t SyntaxNode>) -> BTreeSet<String> {
    let mut bound = blocks.filter(|b| !leaves_block(b)).map(assigned_directly);
    let Some(first) = bound.next() else {
        return BTreeSet::new();
    };
    bound.fold(first, |common, next| common.intersection(&next).cloned().collect())
}

fn bound_by_every_case(statement: &SyntaxNode) -> BTreeSet<String> {
    let cases: Vec<&SyntaxNode> = statement.children.iter().filter(|c| c.kind == "case_block").collect();
    if !cases.iter().any(|case| is_catch_all(case)) {
        return BTreeSet::new();
    }
    in_all(cases.iter().filter_map(|case| case.children.iter().find(|c| c.kind == "block")))
}

fn has_word(node: &SyntaxNode, word: &str) -> bool {
    node.children.iter().any(|c| is_token(c, word))
}

/// The names the code after a `try` statement can rely on: those of the body and `else`, unless a
/// handler falls through without them, and those of the `finally`.
fn bound_by_try(statement: &SyntaxNode) -> BTreeSet<String> {
    let blocks: Vec<&SyntaxNode> = statement.children.iter().filter(|c| c.kind == "block").collect();
    let handlers = statement.children.iter().filter(|c| c.kind == "except_clause").count();
    let Some(body) = blocks.first() else {
        return BTreeSet::new();
    };
    let mut names = assigned_directly(body);
    if has_word(statement, "else")
        && let Some(other) = blocks.get(handlers + 1)
    {
        names.extend(assigned_directly(other));
    }
    for handler in blocks.iter().skip(1).take(handlers).filter(|block| !leaves_block(block)) {
        let bound = assigned_directly(handler);
        names.retain(|name| bound.contains(name));
    }
    if has_word(statement, "finally")
        && let Some(last) = blocks.last()
    {
        names.extend(assigned_directly(last));
    }
    names
}

fn completed_tries(root: &SyntaxNode) -> Vec<CompletedTry> {
    visits(root, &|kind| kind == "try_stmt")
        .into_iter()
        .filter_map(|visit| {
            let node = visit.node;
            if !has_word(node, "finally") {
                return None;
            }
            let names = bound_by_try(node);
            let parent = visit.ancestors.iter().rev().find(|a| a.kind == "block" || a.kind == "file_input")?;
            let last = statement_leaves(parent).last()?.span.end_offset();
            Some(CompletedTry { from: node.span.end_offset(), to: last, names })
        })
        .collect()
}

/// Two names one statement of a `try` body binds together, after a `try` whose handlers either
/// leave or reset the first name to `None` without binding the second: where the first name is
/// known not to be `None`, the second one is bound too.
struct Partnered {
    from: usize,
    to: usize,
    name: String,
    partner: String,
}

fn resets_to_none(handler: &SyntaxNode, name: &str) -> bool {
    let statements = statement_leaves(handler);
    let sets = |statement: &&SyntaxNode| text(statement) == format!("{name}=None");
    statements.iter().any(sets)
}

fn binds_name(handler: &SyntaxNode, name: &str) -> bool {
    assigned_directly(handler).contains(name)
}

/// The pairs of names `(bound, guard)` a tuple assignment of the `try` body binds together, when
/// every handler leaves or resets `guard` to `None` and does not bind `bound`.
fn partners(body: &SyntaxNode, handlers: &[&SyntaxNode]) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for statement in statement_leaves(body).into_iter().filter(|s| s.kind == "expr_stmt") {
        let targets: Vec<Vec<String>> = binding_targets(statement).into_iter().map(target_names).collect();
        for names in targets.iter().filter(|names| names.len() > 1) {
            for (bound, guard) in names.iter().flat_map(|bound| names.iter().map(move |guard| (bound, guard))) {
                let handled = handlers.iter().all(|handler| {
                    leaves_block(handler) || (resets_to_none(handler, guard) && !binds_name(handler, bound))
                });
                if bound != guard && handled && !handlers.is_empty() {
                    pairs.push((bound.clone(), guard.clone()));
                }
            }
        }
    }
    pairs
}

fn partnered_tries(root: &SyntaxNode) -> Vec<Partnered> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "try_stmt") {
        let node = visit.node;
        let blocks: Vec<&SyntaxNode> = node.children.iter().filter(|c| c.kind == "block").collect();
        let handlers = node.children.iter().filter(|c| c.kind == "except_clause").count();
        let (Some(body), Some(parent)) = (
            blocks.first(),
            visit.ancestors.iter().rev().find(|a| a.kind == "block" || a.kind == "file_input"),
        ) else {
            continue;
        };
        let Some(last) = statement_leaves(parent).last().map(|s| s.span.end_offset()) else {
            continue;
        };
        let handled: Vec<&SyntaxNode> = blocks.iter().skip(1).take(handlers).copied().collect();
        for (name, partner) in partners(body, &handled) {
            found.push(Partnered { from: node.span.end_offset(), to: last, name, partner });
        }
    }
    found
}

/// Whether the `if` test holds only when `name` is not `None`.
fn guards_not_none(test: &str, name: &str) -> bool {
    let not_none = format!("{name} is not None");
    test == name
        || test == not_none
        || test.starts_with(&format!("{not_none} and "))
        || test.starts_with(&format!("{name} and "))
}

/// The bodies of the `if`s whose test holds only when the name is not `None`, by name.
fn not_none_bodies(root: &SyntaxNode, names: &BTreeSet<&str>) -> Vec<(String, usize, usize)> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "if_stmt") {
        let Some(test) = visit.node.children.get(1).map(spaced_text) else {
            continue;
        };
        let Some(body) = visit.node.children.iter().find(|c| c.kind == "block") else {
            continue;
        };
        let leaves = statement_leaves(body);
        let (Some(first), Some(last)) = (leaves.first(), leaves.last()) else {
            continue;
        };
        for name in names.iter().filter(|name| guards_not_none(&test, name)) {
            found.push(((*name).to_owned(), first.span.start_offset(), last.span.end_offset()));
        }
    }
    found
}

/// The reads of a partnered name that stand in the body of an `if` that tests its partner.
fn guarded_by_partner(bodies: &[(String, usize, usize)], tries: &[Partnered], hit: &Hit) -> bool {
    tries.iter().any(|run| {
        run.name == hit.value
            && run.from <= hit.span.start_offset()
            && hit.span.end_offset() <= run.to
            && bodies.iter().any(|(guard, from, to)| {
                *guard == run.partner && *from >= run.from && *from <= hit.span.start_offset() && hit.span.end_offset() <= *to
            })
    })
}

/// The body of an `if` (not its `elif` branches), or the first value of a conditional expression:
/// its test, where it runs, and the places of the simple statements it holds directly, which run
/// whenever the test holds. `reads` lists the names of the test that must keep their value, for a
/// conditional expression.
struct IfBody {
    test: String,
    /// The operands of a test that joins them with `and`, each of which holds when the body runs.
    conjuncts: Vec<String>,
    from: usize,
    to: usize,
    direct: Vec<(usize, usize)>,
    reads: Vec<String>,
    /// The places where the body gives a name of its test the constant that makes the test false.
    falsified: Vec<usize>,
}

const COMPOUND: &[&str] = &[
    "if_stmt", "for_stmt", "while_stmt", "try_stmt", "with_stmt", "match_stmt", "funcdef", "classdef",
];

/// Reads that repeat the test of the `if` that bound the name: `if ready: x = 1 ... if ready: use(x)`.
fn if_bodies(root: &SyntaxNode) -> Vec<IfBody> {
    visits(root, &|kind| kind == "if_stmt")
        .into_iter()
        .filter_map(|visit| {
            let condition = visit.node.children.get(1)?;
            let (test, conjuncts) = (text(condition), conjuncts(condition));
            let reads = names_of(condition);
            let body = visit.node.children.iter().find(|c| c.kind == "block")?;
            // The span of the block node is empty, so the body runs from its first statement to its last.
            let leaves = statement_leaves(body);
            let (first, last) = (leaves.first()?, leaves.last()?);
            let direct = leaves
                .iter()
                .filter(|leaf| !COMPOUND.contains(&leaf.kind.as_str()))
                .map(|leaf| (leaf.span.start_offset(), leaf.span.end_offset()))
                .collect();
            let (from, to) = (first.span.start_offset(), last.span.end_offset());
            let falsified = falsified(condition, &leaves);
            Some(IfBody { test, conjuncts, from, to, direct, reads, falsified })
        })
        .collect()
}

/// The statements of a body that make its test false: `ready = False` for `ready`, `done = True`
/// for `not done`.
fn falsified(test: &SyntaxNode, statements: &[&SyntaxNode]) -> Vec<usize> {
    let test = unwrap(test);
    let (name, values): (String, &[&str]) = match test.children.as_slice() {
        [_, negated] if test.kind == "not_test" => (text(negated), &["True", "1"]),
        _ => (text(test), &["False", "None", "0"]),
    };
    statements
        .iter()
        .filter_map(|statement| {
            let [target, equals, value] = statement.children.as_slice() else { return None };
            let falsifies = text(target) == name && text(equals) == "=" && values.contains(&text(value).as_str());
            falsifies.then(|| target.span.start_offset())
        })
        .collect()
}

fn names_of(condition: &SyntaxNode) -> Vec<String> {
    leaves(condition).into_iter().filter(|leaf| leaf.kind == "NAME").map(text).collect()
}

fn conjuncts(test: &SyntaxNode) -> Vec<String> {
    let test = unwrap(test);
    if test.kind != "and_test" {
        return Vec::new();
    }
    test.children.iter().step_by(2).map(text).collect()
}

/// `value if test else other`: the value runs only when the test holds.
fn conditional_values(root: &SyntaxNode) -> Vec<IfBody> {
    visits(root, &|kind| kind == "test")
        .into_iter()
        .filter_map(|visit| {
            let [value, keyword, condition, ..] = visit.node.children.as_slice() else {
                return None;
            };
            let reads = names_of(condition);
            let (from, to) = (value.span.start_offset(), value.span.end_offset());
            (text(keyword) == "if")
                .then(|| IfBody { test: text(condition), conjuncts: conjuncts(condition), from, to, direct: Vec::new(), reads, falsified: Vec::new() })
        })
        .collect()
}

/// A read inside an `if` that holds no assignment of the name, after another `if` with the same test
/// assigned it in a simple statement of its own body: when the read runs the test holds again, so the
/// name is bound as long as the test keeps its value.
fn repeats_binding_test(bodies: &[IfBody], graph: &ControlFlowGraph, writes: &[Span], read: &Span) -> bool {
    bodies.iter().any(|reader| {
        within(&(reader.from, reader.to), read)
            && !writes.iter().any(|w| within(&(reader.from, reader.to), w))
            && bodies.iter().any(|binder| {
                (binder.test == reader.test || reader.conjuncts.contains(&binder.test))
                    && binder.to < reader.from
                    && !binder.reads.iter().any(|name| {
                        writes_of(graph, name).iter().any(|w| {
                            binder.from <= w.start_offset()
                                && w.start_offset() < reader.from
                                && !binder.falsified.contains(&w.start_offset())
                        })
                    })
                    && writes.iter().any(|w| binder.direct.iter().any(|d| within(d, w)))
            })
    })
}

fn within(body: &(usize, usize), place: &Span) -> bool {
    body.0 <= place.start_offset() && place.end_offset() <= body.1
}

fn writes_of(graph: &ControlFlowGraph, name: &str) -> Vec<Span> {
    graph
        .blocks()
        .iter()
        .flat_map(|block| &block.accesses)
        .filter(|a| !matches!(a.kind, AccessKind::Read | AccessKind::Capture) && a.name == name)
        .map(|a| a.span)
        .collect()
}

/// The reads of a file that each problem starts from, found in one pass over the solved graphs.
struct Unassigned {
    filled: HashSet<String>,
    never: Vec<Hit>,
    /// With the place of the graph of each read among the graphs.
    possibly: Vec<(usize, Hit)>,
    looped: Vec<Hit>,
}

fn unassigned(root: &SyntaxNode, flow: &FlowView) -> Unassigned {
    let filled = filled_names(root, flow);
    let loop_targets = unsafe_targets(root, &filled);
    let classes: HashSet<(usize, usize)> = visits(root, &|kind| kind == "classdef")
        .iter()
        .map(|visit| offsets(&visit.node.span))
        .collect();
    let mut found = Unassigned { filled, never: Vec::new(), possibly: Vec::new(), looped: Vec::new() };
    for (at, graph) in flow.graphs.iter().enumerate() {
        let mut locals = local_names(graph);
        if !graph.body().contains('#') {
            locals.retain(|name| !MODULE_GLOBALS.contains(name));
        }
        let outer = enclosing_names(graph, &flow.graphs, &classes);
        let entry = solve(graph, &loop_targets);
        for block in graph.blocks() {
            let Some(start) = &entry[block.id] else { continue };
            for (problem, hit) in reads(block, start, &locals, &outer, &loop_targets) {
                match problem {
                    Problem::NeverBound => found.never.push(hit),
                    Problem::PossiblyUnbound => found.possibly.push((at, hit)),
                    Problem::LoopVariable => found.looped.push(hit),
                }
            }
        }
    }
    found
}

fn in_order(mut found: Vec<Hit>) -> Vec<Hit> {
    found.sort_by_key(|hit| hit.span.start_offset());
    found
}

/// The reads that some path leaves unbound and that nothing else shows to be bound.
fn possibly_unbound(root: &SyntaxNode, flow: &FlowView, raw: &Unassigned) -> Vec<Hit> {
    let mut tests = if_bodies(root);
    tests.extend(conditional_values(root));
    let mut found: Vec<Hit> = raw
        .possibly
        .iter()
        .filter(|(at, hit)| {
            let graph = &flow.graphs[*at];
            !repeats_binding_test(&tests, graph, &writes_of(graph, &hit.value), &hit.span)
        })
        .map(|(_, hit)| hit.clone())
        .collect();
    let imports = import_aliases(root, None);
    drop_bound_later(root, &raw.filled, &imports, &mut found);
    add_finally_reads(root, flow, &imports, &mut found);
    found
}

/// Drops the reads that a loop, a `with`, a `try` or a guard shows to be bound.
fn drop_bound_later(root: &SyntaxNode, filled: &HashSet<String>, imports: &Aliases, found: &mut Vec<Hit>) {
    let entered = entered_loops(root, filled);
    found.retain(|hit| {
        !entered.iter().any(|run| hit.span.start_offset() >= run.span.end_offset() && run.names.contains(&hit.value))
    });
    let completed = completed_tries(root);
    let swallowed = swallowed_bindings(root, imports);
    found.retain(|hit| {
        swallowed.iter().any(|(at, names)| at.end_offset() <= hit.span.start_offset() && names.contains(&hit.value))
            || !completed.iter().any(|run| {
                run.from <= hit.span.start_offset()
                    && hit.span.end_offset() <= run.to
                    && run.names.contains(&hit.value)
            })
    });
    let partnered = partnered_tries(root);
    if !partnered.is_empty() {
        let guards: BTreeSet<&str> = partnered.iter().map(|t| t.partner.as_str()).collect();
        let bodies = not_none_bodies(root, &guards);
        found.retain(|hit| !guarded_by_partner(&bodies, &partnered, hit));
    }
}

/// Adds the reads in a `finally` that the graph does not see and that are not yet in `found`.
fn add_finally_reads(root: &SyntaxNode, flow: &FlowView, imports: &Aliases, found: &mut Vec<Hit>) {
    let late = finally_reads(root, flow, imports);
    let late: Vec<Hit> = late.into_iter().filter(|hit| found.iter().all(|known| known.span != hit.span)).collect();
    found.extend(late);
}

/// A name the body of a `try` without `except` binds with a statement that can raise, read in its
/// `finally`. The graph enters the `finally` only from a completed body, so the raise is read here.
fn finally_reads(root: &SyntaxNode, flow: &FlowView, imports: &Aliases) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "try_stmt") {
        let node = visit.node;
        if !has_word(node, "finally") || node.children.iter().any(|c| c.kind == "except_clause") {
            continue;
        }
        let blocks: Vec<&SyntaxNode> = node.children.iter().filter(|c| c.kind == "block").collect();
        let ([body, .., last], Some(graph)) = (blocks.as_slice(), graph_of(flow, &node.span)) else {
            continue;
        };
        for name in bound_by_a_raising_statement(body) {
            if !bound_outside(flow, graph, &name, &node.span) {
                let mut reads = UnguardedReads { graph, name: &name, imports, found: Vec::new() };
                reads.block(last);
                found.append(&mut reads.found);
            }
        }
    }
    found
}

/// The names whose first binding in `body` can raise, or sits under a statement that can.
fn bound_by_a_raising_statement(body: &SyntaxNode) -> BTreeSet<String> {
    let mut first = BTreeMap::new();
    first_bindings(body, false, &mut first);
    first.into_iter().filter_map(|(name, raises)| raises.then_some(name)).collect()
}

/// Whether each name `block` binds can be left unbound by an exception, by its first binding.
/// A nested `try` with handlers is left to the graph, as the outer one is.
fn first_bindings(block: &SyntaxNode, raising: bool, first: &mut BTreeMap<String, bool>) {
    for statement in statement_leaves(block) {
        match statement.kind.as_str() {
            "expr_stmt" => {
                for name in binding_targets(statement).into_iter().flat_map(target_names) {
                    first.entry(name).or_insert_with(|| raising || may_throw(binding_value(statement)));
                }
            }
            "if_stmt" | "for_stmt" | "while_stmt" | "with_stmt" => compound_bindings(statement, raising, first),
            "try_stmt" if !statement.children.iter().any(|c| c.kind == "except_clause") => {
                for block in statement.children.iter().filter(|c| c.kind == "block") {
                    first_bindings(block, raising, first);
                }
            }
            _ => {}
        }
    }
}

fn compound_bindings(statement: &SyntaxNode, raising: bool, first: &mut BTreeMap<String, bool>) {
    let raising = raising || statement.children.iter().any(|c| c.kind != "block" && may_throw(c));
    for item in statement.children.iter().filter(|c| c.kind == "with_item") {
        let target = item.children.iter().skip_while(|c| !spells(c, "as")).nth(1);
        for name in target.map(target_names).unwrap_or_default() {
            first.entry(name).or_insert(raising);
        }
    }
    for block in statement.children.iter().filter(|c| c.kind == "block") {
        first_bindings(block, raising, first);
    }
}

/// The reads of `name` in a `finally` that nothing guards: those of its statements, of its `if`
/// tests and of its `for`, `while`, `with` and `try` blocks, up to the first one that binds it. A
/// read under an `if` has a guard, as has a test that asks `locals()` and a block whose
/// `NameError` is caught. Each step answers whether the name is bound from there on.
struct UnguardedReads<'a> {
    graph: &'a ControlFlowGraph,
    name: &'a str,
    imports: &'a Aliases,
    found: Vec<Hit>,
}

/// The exceptions that include the `UnboundLocalError` of a read.
const UNBOUND_ERRORS: [&str; 4] = ["NameError", "UnboundLocalError", "Exception", "BaseException"];

fn names_an_unbound_error(node: &SyntaxNode) -> bool {
    leaves(node).iter().any(|leaf| UNBOUND_ERRORS.contains(&text(leaf).as_str()))
}

impl UnguardedReads<'_> {
    fn block(&mut self, block: &SyntaxNode) -> bool {
        statement_leaves(block).into_iter().any(|statement| self.statement(statement))
    }

    fn statement(&mut self, statement: &SyntaxNode) -> bool {
        match statement.kind.as_str() {
            "if_stmt" => match statement.children.get(1) {
                Some(test) if !["locals", "vars", "dir"].iter().any(|ask| text(test).contains(ask)) => self.node(test),
                _ => false,
            },
            "for_stmt" | "while_stmt" => statement.children.iter().any(|child| self.part(child)),
            "with_stmt" => self.with_statement(statement),
            "try_stmt" => self.try_statement(statement),
            "match_stmt" | "funcdef" | "classdef" | "decorated" => false,
            _ => self.node(statement),
        }
    }

    fn part(&mut self, child: &SyntaxNode) -> bool {
        if child.kind == "block" { self.block(child) } else { self.node(child) }
    }

    fn with_statement(&mut self, statement: &SyntaxNode) -> bool {
        let caught = statement.children.iter().any(|item| {
            item.kind == "with_item" && swallows(item, self.imports) && names_an_unbound_error(item)
        });
        statement.children.iter().filter(|c| !caught || c.kind != "block").any(|child| self.part(child))
    }

    fn try_statement(&mut self, statement: &SyntaxNode) -> bool {
        let caught = statement.children.iter().any(|c| {
            c.kind == "except_clause" && (leaves(c).len() == 1 || names_an_unbound_error(c))
        });
        let blocks = statement.children.iter().filter(|c| c.kind == "block");
        blocks.skip(usize::from(caught)).any(|block| self.block(block))
    }

    fn node(&mut self, node: &SyntaxNode) -> bool {
        let span = node.span;
        if writes_of(self.graph, self.name).iter().any(|write| contains(&span, write)) {
            return true;
        }
        let accesses = self.graph.blocks().iter().flat_map(|b| &b.accesses);
        let reads = accesses.filter(|a| a.kind == AccessKind::Read && a.name == self.name && contains(&span, &a.span));
        self.found.extend(reads.map(|a| Hit::with(a.span, self.name)));
        false
    }
}

/// The innermost graph around `place`.
fn graph_of<'g>(flow: &'g FlowView, place: &Span) -> Option<&'g ControlFlowGraph> {
    flow.graphs
        .iter()
        .filter(|graph| contains(&graph.span(), place))
        .min_by_key(|graph| graph.span().end_offset() - graph.span().start_offset())
}

/// Whether the name has a value the `try` at `place` does not give it: a binding before it (a
/// parameter or `None` too), a `global` or `nonlocal` declaration, or a binding of an outer body.
fn bound_outside(flow: &FlowView, graph: &ControlFlowGraph, name: &str, place: &Span) -> bool {
    let before = writes_of(graph, name).iter().any(|write| write.start_offset() < place.start_offset());
    before
        || flow.graphs.iter().any(|outer| {
            outer.span() != graph.span() && contains(&outer.span(), &graph.span()) && !writes_of(outer, name).is_empty()
        })
}

/// A local read when no path to it assigns it.
pub fn used_before_assignment(root: &SyntaxNode, flow: &FlowView, work: &SharedWork) -> Vec<Hit> {
    in_order(work.once(|| unassigned(root, flow)).never.clone())
}

/// A local read when some path to it does not assign it.
pub fn possibly_used_before_assignment(root: &SyntaxNode, flow: &FlowView, work: &SharedWork) -> Vec<Hit> {
    let raw = work.once(|| unassigned(root, flow));
    in_order(possibly_unbound(root, flow, &raw))
}

/// A `for` target read after a loop that may have run zero times.
pub fn undefined_loop_variable(root: &SyntaxNode, flow: &FlowView, work: &SharedWork) -> Vec<Hit> {
    in_order(work.once(|| unassigned(root, flow)).looped.clone())
}
