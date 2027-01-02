//! A plain map held in a field, followed through its writes in the file. A map that is filled while
//! its holder is built and only read afterwards needs no concurrent one, and neither does a map
//! whose every other use holds one and the same lock: a monitor or a `java.util.concurrent.locks`
//! lock. Writes of other files are not seen, so a map with no write here is left alone.
mod held;
mod locks;
mod names;
mod places;
mod set_up;
mod threads;

use crate::domain::checks::bindings::{Binding, plain_name, reassigned, resolve};
use crate::domain::checks::jnodes::{holder_modifiers, kids, name};
use crate::domain::checks::style_nodes::{call_arguments, call_name, type_name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, descendants};
pub(super) use names::type_named;
use names::{BODIES, MEMBER, MethodKey, body_of, called_method, declaring_body, methods_named, type_named as named};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use places::{Place, Site, place, safe_methods};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const EXPRESSION: &str = "expression";
const MUTATORS: [&str; 11] = [
    "put", "putAll", "putIfAbsent", "remove", "clear", "compute", "computeIfAbsent", "computeIfPresent", "merge", "replace", "replaceAll",
];
const VIEWS: [&str; 3] = ["keySet", "values", "entrySet"];
const VIEW_MUTATORS: [&str; 5] = ["remove", "removeIf", "removeAll", "retainAll", "clear"];
/// How many methods of the file a map is followed through, which also ends a recursion.
const HELPER_DEPTH: usize = 3;

/// A field that declares a `Map`, is given a plain one and can be reached by several threads.
struct Subject<'a> {
    /// The names the declaration gives a plain map.
    names: Vec<String>,
    /// The class body that declares the field.
    body: &'a SyntaxNode,
    /// The class bodies around the field, that one included.
    bodies: Vec<&'a SyntaxNode>,
    is_static: bool,
    /// Where the finding goes.
    ty: &'a SyntaxNode,
}

struct Access<'a> {
    write: bool,
    place: Place,
    visit: Visit<'a>,
}

/// The expressions and calls of a file, gathered once for all its fields.
struct Scan<'a> {
    /// In the order of the file.
    expressions: Vec<Visit<'a>>,
    calls: Vec<Visit<'a>>,
    /// Where each method is called, by index into the above; read when a field first asks.
    sites: OnceCell<BTreeMap<MethodKey, Vec<Site>>>,
    /// The expressions that stand for a field of a subject, by the start of the class body that
    /// declares it and its name, so that each field reads only its own.
    fields: HashMap<(usize, String), Vec<usize>>,
}

impl<'a> Scan<'a> {
    fn of(root: &'a SyntaxNode, subjects: &[Subject<'a>]) -> Self {
        let names: BTreeSet<&str> = subjects.iter().flat_map(|subject| &subject.names).map(String::as_str).collect();
        let expressions = visits(root, &|k| k == EXPRESSION);
        let mut fields: HashMap<(usize, String), Vec<usize>> = HashMap::new();
        for (at, visit) in expressions.iter().enumerate() {
            if let Some(field) = denoted(visit, &names) {
                fields.entry(field).or_default().push(at);
            }
        }
        Self { expressions, calls: visits(root, &|k| k == "methodCall"), sites: OnceCell::new(), fields }
    }

    /// The expressions that start inside `node`.
    fn inside(&self, node: &SyntaxNode) -> &[Visit<'a>] {
        let first = self.expressions.partition_point(|visit| visit.node.span.start_offset() < node.span.start_offset());
        let count = self.expressions[first..].partition_point(|visit| visit.node.span.start_offset() <= node.span.end_offset());
        &self.expressions[first..first + count]
    }
}

/// A field declared with the `Map` interface, given a new map that is not a concurrent one, and
/// written after its holder was built.
pub fn use_concurrent_hash_map() -> FindBoxed {
    Box::new(|root, _| {
        let fields = visits(root, &|k| k == "fieldDeclaration");
        // One answer for all the instance fields of a class body, so that its members are read once.
        let mut shown: BTreeMap<usize, bool> = BTreeMap::new();
        let mut is_shown = |field: &Visit<'_>, subject: &Subject<'_>| {
            let body = subject.body.span.start_offset();
            subject.is_static || *shown.entry(body).or_insert_with(|| threads::shown(field, subject))
        };
        let subjects: Vec<Subject<'_>> =
            fields.iter().filter_map(|field| subject(field).filter(|subject| is_shown(field, subject))).collect();
        if subjects.is_empty() {
            return Vec::new();
        }
        let scan = Scan::of(root, &subjects);
        subjects
            .iter()
            .filter(|subject| subject.names.iter().any(|field| changes_unguarded(&scan, subject, field)))
            .map(|subject| Hit::at(subject.ty.span))
            .collect()
    })
}

fn subject<'a>(field: &Visit<'a>) -> Option<Subject<'a>> {
    let ty = field.node.child("typeType")?;
    if type_name(ty, &["java.util."]) != "Map" {
        return None;
    }
    let names = plain_maps(field.node);
    let bodies: Vec<&SyntaxNode> = field.ancestors.iter().copied().filter(|a| BODIES.contains(&a.kind.as_str())).collect();
    let body = *bodies.last()?;
    let holder = field.ancestors.iter().rev().find(|a| a.kind == MEMBER)?;
    let is_static = holder_modifiers(holder).iter().any(|m| m == "static");
    (!names.is_empty()).then_some(Subject { names, body, bodies, is_static, ty })
}

/// The names of the declarators that start from `new X(...)` with an `X` that is not a concurrent map.
fn plain_maps(declaration: &SyntaxNode) -> Vec<String> {
    declaration.child("variableDeclarators")
        .into_iter()
        .flat_map(|list| kids(list, "variableDeclarator"))
        .filter(|declarator| declarator.child("variableInitializer").and_then(|v| v.child(EXPRESSION)).is_some_and(creates_plain_map))
        .filter_map(|declarator| declarator.child("variableDeclaratorId").map(name))
        .collect()
}

fn creates_plain_map(value: &SyntaxNode) -> bool {
    let [new, creator] = value.children.as_slice() else { return false };
    text(new) == "new"
        && creator.child("createdName")
            .is_some_and(|created| !type_name(created, &["java.util.concurrent.", "java.util."]).starts_with("Concurrent"))
}

/// Whether the field is written outside the safe places and its uses there share no lock.
fn changes_unguarded(scan: &Scan<'_>, subject: &Subject<'_>, field: &str) -> bool {
    let accesses = accesses(scan, subject, field);
    let safe = safe_methods(scan, subject, &accesses);
    let outside: Vec<&Access<'_>> = accesses
        .iter()
        .filter(|access| match &access.place {
            Place::Safe => false,
            Place::Unsafe => true,
            Place::Method(method) => !safe.contains(method),
        })
        .collect();
    outside.iter().any(|access| access.write) && !locks::share_a_lock(&outside, subject) && !set_up::only(&outside, subject)
}

fn accesses<'a>(scan: &Scan<'a>, subject: &Subject<'a>, field: &str) -> Vec<Access<'a>> {
    let found = scan.fields.get(&(subject.body.span.start_offset(), field.to_owned()));
    found
        .into_iter()
        .flatten()
        .map(|at| &scan.expressions[*at])
        .map(|visit| Access {
            write: writes(visit) || handed_to_writer(scan, visit, HELPER_DEPTH),
            place: place(visit, subject),
            visit: visit.clone(),
        })
        .collect()
}

/// The field of `names` that the expression of `visit` stands for: by name, qualified by `this` or
/// its class, or through a local that was given it.
fn denoted(visit: &Visit<'_>, names: &BTreeSet<&str>) -> Option<(usize, String)> {
    let Some(written) = plain_name(visit.node) else {
        return selected_field(visit, visit.node, names);
    };
    match resolve(visit, &written) {
        // The value is looked at first: whether the local is reassigned reads its whole scope.
        Some(Binding::Local { value: Some(value), scope }) => {
            given_field(visit, value, names).filter(|_| !reassigned(scope, &written))
        }
        Some(Binding::Local { .. } | Binding::Parameter) => None,
        _ => declared_field_of(visit, written, names),
    }
}

/// The field that the value given to a local is, spelled out, so a local given another local never
/// loops.
fn given_field(visit: &Visit<'_>, value: &SyntaxNode, names: &BTreeSet<&str>) -> Option<(usize, String)> {
    match plain_name(value) {
        Some(written) => declared_field_of(visit, written, names),
        None => selected_field(visit, value, names),
    }
}

fn declared_field_of(visit: &Visit<'_>, field: String, names: &BTreeSet<&str>) -> Option<(usize, String)> {
    let body = names.contains(field.as_str()).then(|| declaring_body(visit, &field)).flatten()?;
    Some((body.span.start_offset(), field))
}

/// The field of `receiver.field` where the receiver selects an object or a class of the file: `this`,
/// the name of a class, or `Class.this`.
fn selected_field(visit: &Visit<'_>, expression: &SyntaxNode, names: &BTreeSet<&str>) -> Option<(usize, String)> {
    let [receiver, dot, selected] = expression.children.as_slice() else { return None };
    let field = (dot.kind == "'.'" && selected.kind == "identifier").then(|| text(selected))?;
    if !names.contains(field.as_str()) {
        return None;
    }
    let receiver = text(receiver);
    let body = if receiver == "this" {
        visit.ancestors.iter().rev().copied().find(|a| BODIES.contains(&a.kind.as_str()))
    } else {
        body_of(named(&visit.ancestors, receiver.strip_suffix(".this").unwrap_or(&receiver))?)
    };
    Some((body?.span.start_offset(), field))
}

/// Whether the expression of `visit` changes the map: a mutating call on it or on one of its views,
/// or a reference to a mutating method of it.
fn writes(visit: &Visit<'_>) -> bool {
    let mut around = visit.ancestors.iter().rev();
    let Some(parent) = around.next() else { return false };
    if referenced_method(parent, visit.node).is_some_and(|method| MUTATORS.contains(&method.as_str())) {
        return true;
    }
    let Some(called) = called_on(parent, visit.node) else { return false };
    if VIEWS.contains(&called.as_str()) {
        let view = around.next().and_then(|outer| called_on(outer, parent));
        return view.is_some_and(|method| VIEW_MUTATORS.contains(&method.as_str()));
    }
    MUTATORS.contains(&called.as_str())
}

/// The method of the call `receiver.method(...)` that `parent` is.
fn called_on(parent: &SyntaxNode, receiver: &SyntaxNode) -> Option<String> {
    let [first, dot, call] = parent.children.as_slice() else { return None };
    (std::ptr::eq(first, receiver) && dot.kind == "'.'" && call.kind == "methodCall").then(|| call_name(call))
}

/// The method of the reference `receiver::method` that `parent` is.
fn referenced_method(parent: &SyntaxNode, receiver: &SyntaxNode) -> Option<String> {
    let [first, colons, method] = parent.children.as_slice() else { return None };
    (std::ptr::eq(first, receiver) && colons.kind == "'::'" && method.kind == "identifier").then(|| text(method))
}

/// Whether the expression of `visit` is an argument of a method of the file that changes the
/// parameter it lands in, itself or through another such method.
fn handed_to_writer(scan: &Scan<'_>, visit: &Visit<'_>, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else { return false };
    let [before @ .., call, _, list] = visit.ancestors.as_slice() else { return false };
    if list.kind != "expressionList" || call.kind != "methodCall" {
        return false;
    }
    let Some((body, method)) = called_method(&Visit { node: call, ancestors: before.to_vec() }) else { return false };
    let arguments = call_arguments(call);
    let Some(position) = arguments.iter().position(|argument| std::ptr::eq(*argument, visit.node)) else { return false };
    methods_named(body, &method)
        .into_iter()
        .filter_map(|method| parameter_at(method, position, arguments.len()).map(|parameter| (method, parameter)))
        .any(|(method, parameter)| changes_parameter(scan, method, &parameter, depth))
}

/// The name of the parameter at `position` of a method that takes `count` of them.
fn parameter_at(method: &SyntaxNode, position: usize, count: usize) -> Option<String> {
    let parameters: Vec<&SyntaxNode> = descendants(method.child("formalParameters")?, "variableDeclaratorId");
    (parameters.len() == count).then(|| parameters.get(position).map(|id| name(id)))?
}

fn changes_parameter(scan: &Scan<'_>, method: &SyntaxNode, parameter: &str, depth: usize) -> bool {
    scan.inside(method)
        .iter()
        .filter(|visit| visit.ancestors.iter().any(|a| std::ptr::eq(*a, method)))
        .filter(|visit| is_parameter(visit, visit.node, parameter))
        .any(|visit| writes(visit) || handed_to_writer(scan, visit, depth))
}

/// Whether the expression is the parameter, by name or through a local that was given it.
fn is_parameter(visit: &Visit<'_>, expression: &SyntaxNode, parameter: &str) -> bool {
    let Some(written) = plain_name(expression) else { return false };
    match resolve(visit, &written) {
        Some(Binding::Parameter) => written == parameter,
        Some(Binding::Local { value: Some(value), scope }) => {
            !reassigned(scope, &written) && plain_name(value).is_some_and(|given| given == parameter)
        }
        _ => false,
    }
}
