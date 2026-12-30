//! `Mutex<bool>` that a `Condvar` waits on, which has no atomic form: the mutex whose guard a `wait` of the file
//! takes, the one in a tuple with its `Condvar`, or else the only mutex beside one. Where a wait does not show its
//! mutex, every mutex beside a `Condvar` is left alone.
use super::declared_paths::is_standard;
use crate::domain::trees::{all, child, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const DECLARATIONS: [&str; 5] = ["struct_", "function_", "enumeration", "typeAlias", "staticItem"];
const WAITS: [&str; 4] = ["wait", "wait_while", "wait_timeout", "wait_timeout_while"];
/// The nodes that give a `Mutex<bool>` below them its name.
const NAMED: [&str; 3] = ["structField", "functionParam", "staticItem"];

/// The path segments of the `Mutex<bool>`s of the file that a `Condvar` goes with.
pub fn beside_condvar(root: &SyntaxNode) -> Vec<Span> {
    if !is_standard(root, "Condvar") {
        return Vec::new();
    }
    let file = File::of(root);
    let mut found = Vec::new();
    file.visit(root, file.has_condvar(root), &mut found);
    found
}

/// What the file says about its condition variables.
struct File {
    /// `Condvar` and the names it is imported as.
    condvars: BTreeSet<String>,
    waited: Waited,
}

/// The names of the mutexes that the `wait` calls of the file wait on, and `None` for a wait whose mutex is unknown.
type Waited = BTreeSet<Option<String>>;

impl File {
    fn of(root: &SyntaxNode) -> Self {
        let mut condvars = BTreeSet::from(["Condvar".to_owned()]);
        condvars.extend(all(root, "useDeclaration").iter().filter_map(|one| renamed(&text(one))));
        let mut named = Vec::new();
        for kind in NAMED {
            every(root, kind, &mut named);
        }
        let mutex_names: Waited = named.iter().filter(|one| !segments(one, "Mutex<").is_empty()).map(|one| name_of(one)).collect();
        let mut waited = BTreeSet::new();
        waited_on(root, root, &mut waited);
        let waited = waited.into_iter().map(|name| name.filter(|name| mutex_names.contains(&Some(name.clone())))).collect();
        Self { condvars, waited }
    }

    fn has_condvar(&self, node: &SyntaxNode) -> bool {
        let mut names = Vec::new();
        every(node, "identifier", &mut names);
        names.iter().any(|name| self.condvars.contains(&text(name)))
    }

    fn visit(&self, node: &SyntaxNode, file_has_condvar: bool, found: &mut Vec<Span>) {
        // A static has no declaration around it to hold its `Condvar`, so the file has to wait on something.
        let paired_static = node.kind == "staticItem" && file_has_condvar && !self.waited.is_empty();
        if DECLARATIONS.contains(&node.kind.as_str()) && (self.has_condvar(node) || paired_static) {
            self.excuse(node, found);
            return;
        }
        node.children.iter().for_each(|c| self.visit(c, file_has_condvar, found));
    }

    fn excuse(&self, declaration: &SyntaxNode, found: &mut Vec<Span>) {
        let all_mutexes = mutexes(declaration);
        if self.waited.contains(&None) {
            found.extend(all_mutexes.iter().map(|m| m.span));
            return;
        }
        let mut tuples = Vec::new();
        every(declaration, "tupleType", &mut tuples);
        for tuple in tuples.into_iter().filter(|tuple| self.has_condvar(tuple)) {
            found.extend(mutexes(tuple).iter().map(|m| m.span));
        }
        let mut named = Vec::new();
        for kind in NAMED {
            every(declaration, kind, &mut named);
        }
        for one in named.iter().filter(|one| self.waited.contains(&name_of(one))) {
            found.extend(mutexes(one).iter().map(|m| m.span));
        }
        if self.waited.is_empty() && all_mutexes.len() == 1 && segments(declaration, "Mutex<").len() == 1 {
            found.extend(all_mutexes.iter().map(|m| m.span));
        }
    }
}

/// The name that a `use` gives `Condvar` with `as`.
fn renamed(declaration: &str) -> Option<String> {
    let (_, after) = declaration.split_once("Condvaras")?;
    let name: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    (!name.is_empty()).then_some(name)
}

/// The name of a field, a parameter or a static.
fn name_of(node: &SyntaxNode) -> Option<String> {
    child(node, "identifier")
        .map(text)
        .or_else(|| all(node, "identifierPattern").first().and_then(|p| child(p, "identifier")).map(text))
}

fn mutexes(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    segments(node, "Mutex<bool>")
}

/// The path segments below `node` that start with `written`.
fn segments<'a>(node: &'a SyntaxNode, written: &str) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    every(node, "typePathSegment", &mut found);
    found.retain(|segment| text(segment).starts_with(written));
    found
}

fn every<'a>(node: &'a SyntaxNode, kind: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
    }
    node.children.iter().for_each(|c| every(c, kind, found));
}

/// Adds, for each `wait(guard)` at or below `node`, the name of the mutex the guard is of, read in `function`, the
/// function around it.
fn waited_on(node: &SyntaxNode, function: &SyntaxNode, found: &mut Waited) {
    let function = if node.kind == "function_" { node } else { function };
    let method = child(node, "pathExprSegment").map(text);
    if node.kind == "expression" && method.is_some_and(|m| WAITS.contains(&m.as_str())) {
        let guard = child(node, "callParams").and_then(|args| child(args, "expression"));
        if let Some(guard) = guard {
            let written = text(guard);
            let name = written.strip_prefix("&mut").unwrap_or(&written);
            found.insert(locked(name).or_else(|| guard_of(function, name, node.span)));
        }
    }
    node.children.iter().for_each(|c| waited_on(c, function, found));
}

/// The last name before `.lock()`.
fn locked(value: &str) -> Option<String> {
    let (before, _) = value.split_once(".lock()")?;
    let name = before.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// The mutex of the last `let guard = ..` of `function` before the wait, when it is a `mutex.lock()`.
fn guard_of(function: &SyntaxNode, guard: &str, wait: Span) -> Option<String> {
    let mut lets = Vec::new();
    every(function, "letStatement", &mut lets);
    let binds = |one: &&SyntaxNode| {
        one.span.start_offset() < wait.start_offset()
            && child(one, "patternNoTopAlt").is_some_and(|p| all(p, "identifier").iter().any(|name| text(name) == guard))
    };
    let last = lets.into_iter().rfind(binds)?;
    child(last, "expression").and_then(|value| locked(&text(value)))
}
