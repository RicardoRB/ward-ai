//! Who besides a runner can call the `setup` of a class: a `setup` defines attributes only when the
//! file neither creates an object of the class nor calls `setup` on one outside set-up.
use super::class_hierarchy::{Hierarchy, Lineage};
use super::helpers::{of_kinds, unwrap_any};
use super::name_table::Bind;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

/// The set-up method whose meaning depends on the class it runs for.
pub(super) const SETUP: &str = "setup";

/// The name of the first parameter of a method.
pub(super) fn first_parameter(method: &SyntaxNode) -> Option<String> {
    let parameters = method.children.iter().find(|c| c.kind == "parameters")?;
    let first = of_kinds(parameters, &["tfpdef"]).into_iter().next()?;
    first.node.children.first().map(text)
}

/// A method of a class of the file, and that class: where an expression is written.
struct Place<'t> {
    class: usize,
    method: &'t SyntaxNode,
}

/// What the file does with its classes, read once for all of them.
pub(super) struct SetupUses<'t> {
    subclasses: Vec<Vec<usize>>,
    /// The classes that the file creates, or calls `setup` on through an annotated name.
    used: BTreeSet<usize>,
    /// The methods that call `self.setup()` and do not run at set-up.
    own_calls: Vec<Place<'t>>,
}

impl<'t> SetupUses<'t> {
    pub(super) fn of(root: &'t SyntaxNode, hierarchy: &Hierarchy<'_, 't>) -> Self {
        let mut uses = Self { subclasses: hierarchy.subclasses(), used: BTreeSet::new(), own_calls: Vec::new() };
        let reader = Reader { hierarchy };
        for visit in of_kinds(root, &["atom_expr"]) {
            uses.used.extend(reader.created(&visit));
            uses.used.extend(reader.called_through_annotation(&visit));
            uses.own_calls.extend(reader.own_call(&visit));
        }
        uses.drop_set_up_calls(hierarchy);
        uses
    }

    /// Leaves out each `self.setup()` that runs at set-up for its class or for a subclass of it.
    fn drop_set_up_calls(&mut self, hierarchy: &Hierarchy<'_, 't>) {
        let mut calls = std::mem::take(&mut self.own_calls);
        calls.retain(|call| !self.family(call.class).into_iter().any(|class| hierarchy.runs_at_set_up(class, call.method)));
        self.own_calls = calls;
    }

    /// Whether the file creates the class of the lineage or a subclass of it, or calls its `setup`
    /// outside set-up.
    pub(super) fn used(&self, lineage: &Lineage<'_, '_>) -> bool {
        let family = self.family(lineage.judged);
        let calls_it = |call: &Place<'t>| family.contains(&call.class) || lineage.indices.contains(&call.class);
        !family.is_disjoint(&self.used) || self.own_calls.iter().any(calls_it)
    }

    /// The class and its subclasses in the file.
    fn family(&self, class: usize) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        let mut pending = vec![class];
        while let Some(at) = pending.pop() {
            if found.insert(at) {
                pending.extend(&self.subclasses[at]);
            }
        }
        found
    }
}

/// The parts of an expression after a leading `await`.
fn parts(expression: &SyntaxNode) -> &[SyntaxNode] {
    let children = expression.children.as_slice();
    let awaited = children.first().is_some_and(|c| text(c) == "await");
    &children[usize::from(awaited)..]
}

fn opens_call(trailer: &SyntaxNode) -> bool {
    trailer.children.first().is_some_and(|c| text(c) == "(")
}

/// The receiver of `receiver.setup()`.
fn setup_receiver(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let [receiver, attribute, arguments, ..] = parts(expression) else {
        return None;
    };
    let [dot, name] = attribute.children.as_slice() else {
        return None;
    };
    (text(dot) == "." && text(name) == SETUP && opens_call(arguments)).then_some(receiver)
}

/// Reads one expression against the classes of the file.
struct Reader<'h, 'a, 't> {
    hierarchy: &'h Hierarchy<'a, 't>,
}

impl<'t> Reader<'_, '_, 't> {
    /// The method, directly in a class, around a node with these ancestors.
    fn place(&self, ancestors: &[&'t SyntaxNode]) -> Option<Place<'t>> {
        let class = ancestors.iter().rposition(|a| a.kind == "classdef")?;
        let method = ancestors[class..].iter().find(|a| a.kind == "funcdef")?;
        Some(Place { class: self.hierarchy.index_of(ancestors[class])?, method })
    }

    /// The class that `Name(...)`, `cls(...)`, `type(self)(...)` or `self.__class__(...)` creates.
    fn created(&self, visit: &Visit<'t>) -> Option<usize> {
        let found = parts(visit.node);
        let head = found.first()?;
        let second = found.get(1)?;
        let name = text(head);
        if opens_call(second) {
            let third = found.get(2);
            let of_self = name == "type" && text(second) == "(self)" && third.is_some_and(opens_call);
            return self.created_by_name(visit, &name, of_self);
        }
        let of_self = name == "self" && text(second) == ".__class__" && found.get(2).is_some_and(opens_call);
        of_self.then(|| self.place(&visit.ancestors)).flatten().map(|place| place.class)
    }

    fn created_by_name(&self, visit: &Visit<'t>, name: &str, of_self: bool) -> Option<usize> {
        let place = self.place(&visit.ancestors);
        let of_class = name == "cls"
            && place.as_ref().is_some_and(|place| first_parameter(place.method).as_deref() == Some(name));
        if of_self || of_class {
            return place.map(|place| place.class);
        }
        let scope = self.hierarchy.table().scope_at(&visit.ancestors);
        self.hierarchy.class_named(scope, name)
    }

    /// Where `self.setup()` is written.
    fn own_call(&self, visit: &Visit<'t>) -> Option<Place<'t>> {
        setup_receiver(visit.node).filter(|receiver| text(receiver) == "self")?;
        self.place(&visit.ancestors)
    }

    /// The classes of the annotations of `name` in `name.setup()`, when every binding of the name
    /// is an annotation that names a class of the file.
    fn called_through_annotation(&self, visit: &Visit<'t>) -> Vec<usize> {
        let Some(receiver) = setup_receiver(visit.node) else {
            return Vec::new();
        };
        let table = self.hierarchy.table();
        let scope = table.scope_at(&visit.ancestors);
        let binds = table.lookup(scope, &text(receiver)).unwrap_or_default();
        let classes: Option<Vec<usize>> = binds.iter().map(|bind| self.annotated_class(scope, bind)).collect();
        classes.unwrap_or_default()
    }

    fn annotated_class(&self, scope: usize, bind: &Bind<'t>) -> Option<usize> {
        let Bind::Annotation(annotation) = bind else {
            return None;
        };
        let written = text(unwrap_any(annotation));
        self.hierarchy.class_named(scope, written.trim_matches(['"', '\'']))
    }
}
