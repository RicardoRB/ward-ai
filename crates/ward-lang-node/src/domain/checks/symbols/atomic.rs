//! Reports an assignment that may overwrite a newer value, because an `await` or `yield` paused the
//! function between reading the variable and writing it: `total += await next()`,
//! `total = total + await next()`, and `if (!cache) { cache = await load(); }`. A property assigned
//! through an object that was read before the pause is reported the same way, whatever property was
//! read.
//!
//! Only variables the function does not own are tracked (a variable declared outside it, or a global);
//! a local cannot change while the function is paused. A read after the pause makes the value fresh
//! again. Both branches of an `if` start from the same state and their states join afterwards, except
//! a branch that ends in `return`, `throw`, `break` or `continue`.
//!
//! A write inside a `finally` block is not reported: it restores a value the function saved.
//!
//! shortcut: loops, `switch`, `try`, and conditional expressions are read in source order, as one
//! path, and a loop body is read once; destructuring assignments and an update expression (`x++`) are
//! not writes; the object of an assigned property is not counted as a read of the object; upgrade by
//! walking the control-flow graph of the function.

use super::tree::{dotted_name, is_function};
use crate::domain::checks::scoped::support::{ViewedCheck, covers, sort_by_start};
use crate::domain::project::occurrences::{Occurrence, Role, occurrences};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, NameReference};
use ward_analysis_engine::domain::check::{ScopeView, first_leaf, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The children of an assignment: the target, the operator and the value.
const ASSIGNMENT_PARTS: usize = 3;

const TERMINATORS: [&str; 4] = ["returnStatement", "throwStatement", "breakStatement", "continueStatement"];

/// The check; `{value}` of the message is the variable or the object.
#[derive(Debug, Clone)]
pub struct AtomicUpdateCheck {
    message: String,
}

impl AtomicUpdateCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// What the function has read, and what it has read before a pause without reading it again.
#[derive(Clone, Default)]
struct State {
    read: BTreeSet<String>,
    outdated: BTreeSet<String>,
}

impl State {
    fn pause(&mut self) {
        let read = std::mem::take(&mut self.read);
        self.outdated.extend(read);
    }

    fn read(&mut self, name: &str) {
        self.read.insert(name.to_owned());
        self.outdated.remove(name);
    }

    fn join(&mut self, other: &Self) {
        self.read.extend(other.read.iter().cloned());
        self.outdated.extend(other.outdated.iter().cloned());
    }
}

struct Walker<'a> {
    function: &'a SyntaxNode,
    seen: &'a HashMap<usize, &'a Occurrence>,
    references: &'a HashMap<usize, &'a NameReference>,
    message: &'a str,
    in_finally: bool,
    found: Vec<RuleMatch>,
}

fn is_assignment(node: &SyntaxNode) -> bool {
    node.kind == "singleExpression"
        && node.children.len() == ASSIGNMENT_PARTS
        && (node.children[1].kind == "'='" || node.children[1].kind == "assignmentOperator")
}

fn terminates(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        kind if TERMINATORS.contains(&kind) => true,
        "statement" | "block" | "statementList" => node.children.iter().rfind(|child| !matches!(child.kind.as_str(), "'{'" | "'}'" | "comment")).is_some_and(terminates),
        _ => false,
    }
}

impl Walker<'_> {
    fn walk(&mut self, node: &SyntaxNode, state: &mut State) {
        if is_function(node) && !std::ptr::eq(node, self.function) {
            return;
        }
        if node.kind == "ifStatement" {
            return self.branch(node, state);
        }
        if node.kind == "finallyProduction" {
            return self.cleanup(node, state);
        }
        if is_assignment(node) {
            return self.assignment(node, state);
        }
        if node.kind == "Identifier" {
            if let Some(occurrence) = self.seen.get(&node.span.start_offset())
                && occurrence.role == Role::Reference
                && !occurrence.after_dot
            {
                state.read(&occurrence.name);
            }
            return;
        }
        let paused_after = (node.kind == "singleExpression" && node.children.first().is_some_and(|c| c.kind == "'await'")) || node.kind == "yieldStatement";
        for child in &node.children {
            self.walk(child, state);
        }
        if paused_after {
            state.pause();
        }
    }

    /// A `finally` block restores what the function changed (a saved value, a mock), whatever the pause
    /// before it did, so its writes are not reported.
    fn cleanup(&mut self, node: &SyntaxNode, state: &mut State) {
        let outer = std::mem::replace(&mut self.in_finally, true);
        node.children.iter().for_each(|child| self.walk(child, state));
        self.in_finally = outer;
    }

    fn branch(&mut self, node: &SyntaxNode, state: &mut State) {
        let first = node.children.iter().position(|child| child.kind == "statement").unwrap_or(node.children.len());
        node.children[..first].iter().for_each(|child| self.walk(child, state));
        let branches: Vec<&SyntaxNode> = node.children[first..].iter().filter(|child| child.kind == "statement").collect();
        let has_else = branches.len() > 1;
        let before = state.clone();
        let mut joined: Option<State> = None;
        let mut arms: Vec<(&SyntaxNode, State)> = branches.iter().map(|branch| (*branch, before.clone())).collect();
        if !has_else {
            joined = Some(before.clone());
        }
        for (branch, arm) in &mut arms {
            self.walk(branch, arm);
            if !terminates(branch) {
                match &mut joined {
                    Some(all) => all.join(arm),
                    None => joined = Some(arm.clone()),
                }
            }
        }
        *state = joined.unwrap_or(before);
    }

    fn assignment(&mut self, node: &SyntaxNode, state: &mut State) {
        let (target, operator, value) = (&node.children[0], &node.children[1], &node.children[2]);
        let name = dotted_name(target);
        let root = name.as_deref().map(|name| name.split('.').next().unwrap_or(name).to_owned());
        let property = name.as_deref().is_some_and(|name| name.contains('.'));
        let Some(root) = root.filter(|root| root != "this") else {
            self.walk(target, state);
            self.walk(value, state);
            return;
        };
        if operator.kind != "'='" && !property {
            state.read(&root);
        }
        self.walk(value, state);
        if let Some(leaf) = first_leaf(target)
            && state.outdated.contains(&root)
            && !self.in_finally
            && self.shared(leaf.span, property)
        {
            self.found.push(RuleMatch::at(leaf.span, self.message.replace("{value}", &root)));
        }
        state.outdated.remove(&root);
    }

    /// Whether the name written at `span` can change while this function is paused: it is not
    /// declared inside the function, or, for a property, it is a parameter.
    fn shared(&self, span: Span, property: bool) -> bool {
        let Some(binding) = self.references.get(&span.start_offset()).and_then(|reference| reference.resolved.as_ref()) else {
            return true;
        };
        let outside = !covers(&self.function.span, &binding.declaration);
        outside || (property && binding.kind == BindingKind::Parameter)
    }
}

/// Whether the function stops at an `await` or a `yield`.
fn pauses(node: &SyntaxNode) -> bool {
    let marked = |n: &SyntaxNode| n.children.iter().any(|child| matches!(child.kind.as_str(), "'async'" | "'*'"));
    marked(node) || node.children.iter().any(|child| child.kind == "propertyMemberBase" && marked(child))
}

impl ViewedCheck for AtomicUpdateCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let seen_all = occurrences(root);
        let seen: HashMap<usize, &Occurrence> = seen_all.iter().map(|o| (o.span.start_offset(), o)).collect();
        let references: HashMap<usize, &NameReference> = view.scopes().references().iter().map(|r| (r.span.start_offset(), r)).collect();
        let mut found = Vec::new();
        for visit in visits(root, &|kind| matches!(kind, "functionDeclaration" | "arrowFunctionDeclaration" | "anonymousFunction" | "propertyMemberDeclaration")) {
            if !pauses(visit.node) {
                continue;
            }
            let mut walker = Walker { function: visit.node, seen: &seen, references: &references, message: &self.message, in_finally: false, found: Vec::new() };
            walker.walk(visit.node, &mut State::default());
            found.extend(walker.found);
        }
        found.dedup_by_key(|m| m.span.map(|s| s.start_offset()));
        sort_by_start(&mut found);
        found
    }
}
