//! A string built with `+=` in a loop. A string that the turn declares is new in each turn, unless
//! what fills it grows from turn to turn.
use crate::domain::checks::bindings::{Binding, is_loop, plain_name, resolve};
use crate::domain::checks::jnodes::{kids, simple_name};
use crate::domain::checks::jsyntax::is_assignment;
use crate::domain::checks::scope::{self, referred};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const EXPRESSION: &str = "expression";
const NUMERIC: [&str; 17] = [
    "byte", "short", "int", "long", "float", "double", "char", "boolean", "Integer", "Long", "Double", "Float",
    "Short", "Byte", "BigDecimal", "BigInteger", "AtomicInteger",
];
/// The methods that add to the object they are called on.
const APPENDING: [&str; 2] = ["append", "insert"];

fn is_number(written: &str) -> bool {
    NUMERIC.contains(&simple_name(written)) || simple_name(written) == "AtomicLong"
}

/// `x += "..."` in a loop, where `x` is no number.
pub fn concatenation_in_loop() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter_map(|visit| {
                let [target, operator, value] = visit.node.children.as_slice() else {
                    return None;
                };
                let name = plain_name(target).filter(|_| operator.kind == "'+='" && has_string(value))?;
                let around = *visit.ancestors.iter().rfind(|node| is_loop(node))?;
                (!is_numeric(root, &visit, target, &name) && !new_each_turn(&visit, around, &name))
                    .then(|| Hit::at(visit.node.span))
            })
            .collect()
    })
}

fn has_string(value: &SyntaxNode) -> bool {
    std::iter::once(value)
        .chain(all_descendants(value))
        .any(|node| matches!(node.kind.as_str(), "STRING_LITERAL" | "TEXT_BLOCK"))
}

/// Whether the declaration that `target` means writes a number type.
fn is_numeric<'a>(root: &'a SyntaxNode, visit: &Visit<'a>, target: &'a SyntaxNode, name: &str) -> bool {
    let declared = referred(root, &visit.ancestors, target).map(|found| found.ty).unwrap_or_default();
    if !declared.is_empty() {
        return is_number(&declared);
    }
    visit
        .ancestors
        .iter()
        .rev()
        .filter_map(|node| node.child("forControl").and_then(|control| control.child("enhancedForControl")))
        .find(|each| each.child("variableDeclaratorId").is_some_and(|id| text(id) == name))
        .and_then(|each| each.child("typeType"))
        .is_some_and(|written| is_number(&text(written)))
}

/// The written type of the variable that `name` means at `visit`.
fn declared_as<'a>(visit: &Visit<'a>, name: &str) -> Option<String> {
    scope::resolve(&visit.ancestors, visit.node, name).map(|declared| declared.ty)
}

/// The body of a loop statement.
fn body(around: &SyntaxNode) -> Option<&SyntaxNode> {
    around.children.iter().find(|child| child.kind == "statement")
}

fn within(node: &SyntaxNode, outer: &SyntaxNode) -> bool {
    node.span.start_offset() >= outer.span.start_offset() && node.span.end_offset() <= outer.span.end_offset()
}

/// Whether the body of the loop declares `name`, and no value it gets comes from a variable of
/// outside the body that grows in the loop.
fn new_each_turn(visit: &Visit, around: &SyntaxNode, name: &str) -> bool {
    let Some(body) = body(around) else {
        return false;
    };
    match resolve(visit, name) {
        Some(Binding::Local { scope, .. }) if within(scope, body) => {
            let reads = Reads::of(around);
            let inside = declared_below(body);
            // A counter grows but carries no text over.
            let counter = |other: &str| {
                declared_as(visit, other).is_some_and(|written| is_number(&written))
            };
            !reads
                .reached(name)
                .iter()
                .any(|other| !inside.contains(other) && !counter(other) && reads.reached(other).contains(other))
        }
        _ => false,
    }
}

fn declared_below(body: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(body)
        .into_iter()
        .filter(|node| node.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

/// The names that each variable of a loop is filled from there.
struct Reads(BTreeMap<String, BTreeSet<String>>);

impl Reads {
    fn of(around: &SyntaxNode) -> Self {
        let mut reads = Self(BTreeMap::new());
        for node in all_descendants(around) {
            reads.declaration(node);
            reads.assignment(node);
            reads.appending(node);
        }
        reads
    }

    fn add(&mut self, name: String, value: &SyntaxNode) {
        self.0.entry(name).or_default().extend(names_read(value));
    }

    fn declaration(&mut self, node: &SyntaxNode) {
        if node.kind == "variableDeclarator"
            && let Some((id, value)) = node.child("variableDeclaratorId").zip(node.child("variableInitializer"))
        {
            self.add(text(id), value);
        }
        if node.kind == "localVariableDeclaration"
            && let Some((id, value)) = node.child("identifier").zip(node.child(EXPRESSION))
        {
            self.add(text(id), value);
        }
    }

    fn assignment(&mut self, node: &SyntaxNode) {
        if !is_assignment(node) {
            return;
        }
        let [target, operator, value] = node.children.as_slice() else {
            return;
        };
        let Some(name) = plain_name(target).or_else(|| this_field(target)) else {
            return;
        };
        // A compound assignment keeps what the variable held.
        if operator.kind != "'='" && operator.kind != "'+='" {
            return;
        }
        if operator.kind == "'+='" {
            self.0.entry(name.clone()).or_default().insert(name.clone());
        }
        self.add(name, value);
    }

    fn appending(&mut self, node: &SyntaxNode) {
        let [receiver, _, call] = node.children.as_slice() else {
            return;
        };
        let appends = call.kind == "methodCall"
            && call.child("identifier").is_some_and(|id| APPENDING.contains(&text(id).as_str()));
        if let Some(name) = plain_name(receiver).filter(|_| appends) {
            self.0.entry(name.clone()).or_default().insert(name.clone());
            self.add(name, call);
        }
    }

    /// The names that `name` is filled from, directly or through others.
    fn reached(&self, name: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut pending = vec![name.to_owned()];
        while let Some(next) = pending.pop() {
            for other in self.0.get(&next).into_iter().flatten() {
                if found.insert(other.clone()) {
                    pending.push(other.clone());
                }
            }
        }
        found
    }
}

/// The field of `this.name`.
fn this_field(expression: &SyntaxNode) -> Option<String> {
    let [owner, dot, member] = expression.children.as_slice() else {
        return None;
    };
    (dot.kind == "'.'" && member.kind == "identifier" && text(owner) == "this").then(|| text(member))
}

/// The variables that `value` reads: simple names and fields of `this`.
fn names_read(value: &SyntaxNode) -> Vec<String> {
    std::iter::once(value)
        .chain(all_descendants(value))
        .filter(|node| node.kind == EXPRESSION)
        .filter_map(|node| plain_name(node).or_else(|| this_field(node)))
        .chain(kids(value, "identifier").into_iter().map(text))
        .collect()
}
