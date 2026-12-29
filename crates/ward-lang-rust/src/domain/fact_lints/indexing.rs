//! The check of a function that indexes one slice or `Vec` at 0, 1 and 2 and never looks at its length: each index
//! can panic by itself, and one assertion before the first would say what the function needs.
use super::shapes::{every, method_call, unwrapped};
use super::typed::{integer_value, looked_through};
use super::{EXPRESSIONS, FactCheck};
use crate::domain::trees::{child, children, leaves, name, text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;

/// The indexes that make a function one to report.
const POSITIONS: [u128; 3] = [0, 1, 2];

/// Macros that state or test something about a value before it is used.
const ASSERTIONS: [&str; 7] = ["assert", "assert_eq", "assert_ne", "debug_assert", "debug_assert_eq", "debug_assert_ne", "matches"];

/// Methods that look at the length of a sequence, or cut it by length.
const LENGTH_CHECKS: [&str; 8] = ["len", "is_empty", "get", "first", "split_at", "split_first", "chunks", "windows"];

/// Methods whose items or pieces have a length that the call states.
const FIXED_PIECES: [&str; 7] = ["chunks_exact", "chunks_exact_mut", "rchunks_exact", "array_chunks", "as_chunks", "windows", "array_windows"];

/// Methods that change how long a `Vec` is.
const RESIZES: [&str; 15] = [
    "push", "pop", "remove", "insert", "clear", "truncate", "swap_remove", "drain", "retain", "resize", "split_off",
    "append", "extend", "extend_from_slice", "dedup",
];

/// One `path[0]`, `path[1]` or `path[2]`, or a higher literal index.
struct Use {
    path: String,
    index: u128,
    /// The branches, arms, closures and loop bodies around it, outermost first.
    regions: Vec<usize>,
    /// How often the value of the path was changed before it.
    version: usize,
    listed: bool,
}

/// The reading of one function body in the order it runs.
struct Body<'t> {
    types: &'t UnitTypeFacts,
    regions: Vec<usize>,
    opened: usize,
    changes: BTreeMap<String, usize>,
    uses: Vec<Use>,
}

/// A function that indexes one slice or `Vec` at 0, 1 and 2 without a look at its length.
#[must_use]
pub fn missing_asserts_for_indexing(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "function_").into_iter().filter(|function| unchecked(function, types)).map(|function| function.span).collect::<Vec<Span>>()
    })
}

fn unchecked(function: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(body) = child(function, "blockExpression") else { return false };
    if checks_length(body) {
        return false;
    }
    let mut read = Body { types, regions: Vec::new(), opened: 0, changes: BTreeMap::new(), uses: Vec::new() };
    read.visit(body);
    if read.uses.is_empty() {
        return false;
    }
    let known = known_lengths(body);
    read.uses.iter().any(|last| !known.contains(&last.path) && !known.contains(root_of(&last.path)) && read.all_positions(last))
}

/// Whether the body asserts something or looks at a length.
fn checks_length(node: &SyntaxNode) -> bool {
    if node.kind == "function_" {
        return false;
    }
    let asserts = matches!(node.kind.as_str(), "macroInvocation" | "macroInvocationSemi")
        && child(node, "simplePath").is_some_and(|path| ASSERTIONS.contains(&text(path).rsplit("::").next().unwrap_or_default()));
    let measures = method_call(node).is_some_and(|call| LENGTH_CHECKS.contains(&call.name.as_str()));
    asserts || measures || node.children.iter().any(checks_length)
}

fn root_of(path: &str) -> &str {
    path.split('.').next().unwrap_or(path)
}

/// The plain name or field path that `node` is, such as `values` or `self.rows.0`.
fn path_of(node: &SyntaxNode) -> Option<String> {
    let node = unwrapped(node);
    match node.children.as_slice() {
        [only] if only.kind == "pathExpression" => {
            let mut all = Vec::new();
            leaves(only, &mut all);
            let [name_leaf] = all.as_slice() else { return None };
            matches!(name_leaf.kind.as_str(), "NON_KEYWORD_IDENTIFIER" | "'self'").then(|| text(name_leaf))
        }
        [owner, dot, field] if dot.kind == "'.'" && matches!(field.kind.as_str(), "identifier" | "tupleIndex") => {
            Some(format!("{}.{}", path_of(owner)?, text(field)))
        }
        _ => None,
    }
}

/// The path a value is taken from, looking through `&`, `*`, `[..]` and `.as_slice()`.
fn source_path(node: &SyntaxNode) -> Option<String> {
    let node = unwrapped(node);
    if let Some(path) = path_of(node) {
        return Some(path);
    }
    match node.children.as_slice() {
        [token, .., inner] if matches!(token.kind.as_str(), "'&'" | "'*'") => source_path(inner),
        [inner, open, ..] if open.kind == "'['" => source_path(inner),
        _ => method_call(node).filter(|call| call.name.starts_with("as_")).and_then(|call| source_path(call.receiver)),
    }
}

/// Whether the type is a slice, a `Vec` or a boxed slice of the standard library, behind any references.
fn growable(ty: &TypeRef) -> bool {
    match ty.name.as_str() {
        "[]" | "Vec" => true,
        "Box" => ty.arguments.first().is_some_and(|held| held.name == "[]"),
        _ => false,
    }
}

impl Body<'_> {
    fn visit(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "function_" => {}
            "closureExpression" => self.region(|body| body.children_of(node)),
            "matchArms" => self.arms(node),
            "ifExpression" | "iteratorLoopExpression" | "predicateLoopExpression" | "infiniteLoopExpression" => self.branches(node),
            "identifierPattern" => self.bound(node),
            _ => self.expression(node),
        }
    }

    fn children_of(&mut self, node: &SyntaxNode) {
        node.children.iter().for_each(|c| self.visit(c));
    }

    fn region(&mut self, inside: impl FnOnce(&mut Self)) {
        self.opened += 1;
        self.regions.push(self.opened);
        inside(self);
        self.regions.pop();
    }

    /// Each arm of a `match`, with its guard and its body, which stand beside it, is a path of its own.
    fn arms(&mut self, node: &SyntaxNode) {
        for arm in node.children.chunk_by(|_, next| next.kind != "matchArm") {
            self.region(|body| arm.iter().for_each(|c| body.visit(c)));
        }
    }

    /// Each block of an `if` or a loop, and each `else if`, is a path of its own.
    fn branches(&mut self, node: &SyntaxNode) {
        for part in &node.children {
            if matches!(part.kind.as_str(), "blockExpression" | "ifExpression") {
                self.region(|body| body.visit(part));
            } else {
                self.visit(part);
            }
        }
    }

    fn bound(&mut self, node: &SyntaxNode) {
        if let Some(identifier) = child(node, "identifier") {
            self.changed(name(identifier));
        }
        self.children_of(node);
    }

    fn changed(&mut self, path: String) {
        *self.changes.entry(path).or_default() += 1;
    }

    /// Records an index, and the changes of a value in the order they happen.
    fn expression(&mut self, node: &SyntaxNode) {
        match node.children.as_slice() {
            [target, assign, value] if assign.kind == "'='" || assign.kind == "compoundAssignOperator" => {
                self.visit(value);
                self.visit(target);
                path_of(target).into_iter().for_each(|path| self.changed(path));
            }
            [base, open, index, _] if open.kind == "'['" => {
                self.children_of(node);
                self.index(base, index);
            }
            [amp, keyword, value] if amp.kind == "'&'" && keyword.kind == "'mut'" => {
                self.visit(value);
                path_of(value).into_iter().for_each(|path| self.changed(path));
            }
            _ => {
                self.children_of(node);
                let resized = method_call(node).filter(|call| RESIZES.contains(&call.name.as_str()));
                resized.and_then(|call| path_of(call.receiver)).into_iter().for_each(|path| self.changed(path));
            }
        }
    }

    fn index(&mut self, base: &SyntaxNode, index: &SyntaxNode) {
        let literal = index.children.first().filter(|c| c.kind == "literalExpression").and_then(|c| integer_value(&text(c)));
        let (Some(index), Some(path)) = (literal, path_of(base)) else { return };
        let listed = looked_through(self.types, base).is_some_and(growable);
        let prefixes = path.match_indices('.').map(|(at, _)| &path[..at]).chain([path.as_str()]);
        let version = prefixes.filter_map(|prefix| self.changes.get(prefix)).sum();
        self.uses.push(Use { index, version, listed, regions: self.regions.clone(), path });
    }

    /// Whether the straight path that ends at the region of `last` reads all of 0, 1 and 2 from the same value, and
    /// does not read one as high as 2 first.
    fn all_positions(&self, last: &Use) -> bool {
        let same: Vec<&Use> = self
            .uses
            .iter()
            .filter(|u| u.path == last.path && u.version == last.version && last.regions.starts_with(&u.regions))
            .collect();
        let low_first = same.first().is_some_and(|first| first.index < POSITIONS[2]);
        low_first && same.iter().all(|u| u.listed) && POSITIONS.iter().all(|wanted| same.iter().any(|u| u.index == *wanted))
    }
}

/// The names and paths whose length the body states: pieces of a fixed size, a `vec!` with its elements written, and
/// a value that a slice pattern takes apart.
fn known_lengths(body: &SyntaxNode) -> BTreeSet<String> {
    let mut known = BTreeSet::new();
    loop {
        let before = known.len();
        pieces(body, &mut known);
        if known.len() == before {
            break;
        }
    }
    listed_and_matched(body, &mut known);
    known
}

/// Adds the names bound from a chain that cuts pieces of a fixed size, or from a name that already holds one.
fn pieces(node: &SyntaxNode, known: &mut BTreeSet<String>) {
    match node.kind.as_str() {
        "iteratorLoopExpression" => bind_from(child(node, "expression"), child(node, "pattern"), known),
        "letStatement" => bind_from(children(node, "expression").next(), child(node, "patternNoTopAlt"), known),
        "matchExpression" => {
            let arms = child(node, "matchArms").into_iter().flat_map(|arms| children(arms, "matchArm"));
            arms.for_each(|arm| bind_from(child(node, "expression"), child(arm, "pattern"), known));
        }
        "expression" => {
            if node.children.first().is_some_and(|c| c.kind == "'let'") {
                bind_from(children(node, "expression").last(), child(node, "pattern"), known);
            }
            closure_arguments(node, known);
        }
        _ => {}
    }
    node.children.iter().for_each(|c| pieces(c, known));
}

/// The closures handed to a method of a chain take the items of the chain.
fn closure_arguments(node: &SyntaxNode, known: &mut BTreeSet<String>) {
    let Some(call) = method_call(node) else { return };
    let closures = call.arguments.iter().filter_map(|a| child(a, "closureExpression"));
    for parameters in closures.filter_map(|c| child(c, "closureParameters")) {
        bind_from(Some(call.receiver), Some(parameters), known);
    }
}

fn bind_from(source: Option<&SyntaxNode>, pattern: Option<&SyntaxNode>, known: &mut BTreeSet<String>) {
    let (Some(source), Some(pattern)) = (source, pattern) else { return };
    if !from_pieces(source, known) {
        return;
    }
    let bindings = every(pattern, "identifierPattern").into_iter().filter_map(|p| child(p, "identifier"));
    known.extend(bindings.map(name));
}

fn from_pieces(node: &SyntaxNode, known: &BTreeSet<String>) -> bool {
    let cuts = method_call(node).is_some_and(|call| FIXED_PIECES.contains(&call.name.as_str()));
    cuts || path_of(node).is_some_and(|path| known.contains(&path)) || node.children.iter().any(|c| from_pieces(c, known))
}

/// Adds the locals built by a `vec!` that writes its length, and the values that a slice pattern takes apart.
fn listed_and_matched(node: &SyntaxNode, known: &mut BTreeSet<String>) {
    let (value, patterns): (Option<&SyntaxNode>, Vec<&SyntaxNode>) = match node.kind.as_str() {
        "letStatement" => {
            let pattern = child(node, "patternNoTopAlt");
            let value = children(node, "expression").next();
            if value.is_some_and(written_vec) {
                known.extend(pattern.map(|p| text(p).trim_start_matches("mut").to_owned()));
            }
            (value, pattern.into_iter().collect())
        }
        "matchExpression" => {
            let arms = child(node, "matchArms").into_iter().flat_map(|arms| children(arms, "matchArm"));
            (child(node, "expression"), arms.filter_map(|arm| child(arm, "pattern")).collect())
        }
        "expression" if node.children.first().is_some_and(|c| c.kind == "'let'") => {
            (children(node, "expression").last(), child(node, "pattern").into_iter().collect())
        }
        _ => (None, Vec::new()),
    };
    if patterns.iter().any(|p| !every(p, "slicePattern").is_empty()) {
        known.extend(value.and_then(source_path));
    }
    node.children.iter().for_each(|c| listed_and_matched(c, known));
}

/// A `vec![a, b, c]`, or a `vec![value; 3]` with a literal count.
fn written_vec(value: &SyntaxNode) -> bool {
    let Some(invocation) = value.children.first().filter(|c| c.kind.starts_with("macroInvocation")) else { return false };
    let is_vec = child(invocation, "simplePath").is_some_and(|path| text(path) == "vec");
    let Some(tokens) = child(invocation, "delimTokenTree").filter(|_| is_vec) else { return false };
    let repeated = child(tokens, "';'").is_some();
    let count = children(tokens, "expression").last();
    !repeated || count.is_some_and(|count| integer_value(&text(count)).is_some())
}
