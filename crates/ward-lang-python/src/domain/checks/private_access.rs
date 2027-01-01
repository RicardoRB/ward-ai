//! Access to a private member of another object. An object of the enclosing class, by how it was
//! built, by its annotation or by a test of its type, is not another object: the class may read
//! its own private members.
use super::bodies::assigned_names;
use super::helpers::{defined_name, of_kinds};
use super::local_bindings::{Bound, binding};
use super::narrowed::narrowed;
use super::private_imports::annotations;
use super::support::Hit;
use crate::domain::flow::{Aliases, import_aliases};
use crate::domain::syntax::{identifier, plain_name, text, unwrap, words};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::Visit;

/// Names that start with `_` and are documented for use from outside: the `namedtuple` methods
/// and fields, `_asdict`, and the `_get_current_object` of a proxy.
const PUBLIC: [&str; 6] = ["_replace", "_asdict", "_fields", "_make", "_field_defaults", "_get_current_object"];

/// What the enclosing classes of a place are.
struct Enclosing<'t> {
    /// Their names.
    classes: BTreeSet<String>,
    /// The first parameter of each of their methods around the place, such as `self` or `cls`.
    firsts: BTreeSet<String>,
    ancestors: &'t [&'t SyntaxNode],
    aliases: &'t Aliases,
}

/// A read or write of `other._name`.
pub fn private_member_access(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let aliases = import_aliases(root, Some(unit.path()));
    // an annotation names a type and reads no member when the code runs
    let written: Vec<(usize, usize)> =
        annotations(root).iter().map(|a| (a.span.start_offset(), a.span.end_offset())).collect();
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| !written.iter().any(|(from, to)| (*from..*to).contains(&visit.node.span.start_offset())))
        .filter(|visit| {
            private_receiver(visit.node).is_some_and(|receiver| {
                !exits_the_process(visit.node)
                    && !is_other_operand(&visit.ancestors, &receiver)
                    && !of_own_class(root, visit, &receiver, &aliases)
            }) || held_in_operator(visit)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// The operator methods whose second parameter is the other operand of the class's own operator.
const OPERATORS: [&str; 12] = [
    "__eq__", "__ne__", "__lt__", "__le__", "__gt__", "__ge__", "__add__", "__sub__", "__mul__", "__and__",
    "__or__", "__xor__",
];

/// `os._exit` is the documented way to end a process without cleanup.
fn exits_the_process(node: &SyntaxNode) -> bool {
    matches!(words(node).as_slice(), [object, dot, member, ..] if object == "os" && dot == "." && member == "_exit")
}

/// The operator method of a class that the place stands in.
fn operator_method<'t>(ancestors: &[&'t SyntaxNode]) -> Option<&'t SyntaxNode> {
    let at = ancestors.iter().rposition(|a| a.kind == "funcdef")?;
    let function = ancestors[at];
    let operator = defined_name(function).is_some_and(|name| OPERATORS.contains(&name.as_str()));
    (operator && is_method(&ancestors[..at])).then_some(function)
}

fn is_other_operand(ancestors: &[&SyntaxNode], receiver: &str) -> bool {
    operator_method(ancestors).is_some_and(|function| {
        let second = of_kinds(function, &["tfpdef"]).get(1).map(|v| identifier_of(v.node));
        !assigned_names(function).contains(receiver) && second.as_deref() == Some(receiver)
    })
}

/// `self.box._size` in an operator method: the operands are of the class, what they hold need not be.
fn held_in_operator(visit: &Visit<'_>) -> bool {
    let [object, first, rest @ ..] = visit.node.children.as_slice() else { return false };
    let Some(function) = operator_method(&visit.ancestors) else { return false };
    let operands: Vec<String> = of_kinds(function, &["tfpdef"]).iter().take(2).map(|v| identifier_of(v.node)).collect();
    let of_operand = plain_name(object).is_some_and(|name| operands.contains(&identifier(name)));
    let held = attribute(first).is_some_and(|name| name != "__class__");
    // the first private member reached through plain attributes
    let reached = rest.iter().map_while(attribute).any(|name| is_private(&name));
    of_operand && held && reached
}

/// The name of `.name`.
fn attribute(trailer: &SyntaxNode) -> Option<String> {
    (trailer.children.len() == 2 && text(&trailer.children[0]) == ".").then(|| identifier(&trailer.children[1]))
}

fn is_private(name: &str) -> bool {
    name.starts_with('_') && !name.starts_with("__") && !PUBLIC.contains(&name)
}

fn identifier_of(parameter: &SyntaxNode) -> String {
    words(parameter).first().cloned().unwrap_or_default()
}

/// The name before `._member`, when it is not `self` or `cls`.
fn private_receiver(node: &SyntaxNode) -> Option<String> {
    let [object, member, ..] = node.children.as_slice() else { return None };
    let private = is_private(&attribute(member)?);
    let receiver = identifier(plain_name(object)?);
    (private && receiver != "self" && receiver != "cls").then_some(receiver)
}

fn of_own_class<'t>(root: &'t SyntaxNode, visit: &Visit<'t>, receiver: &str, aliases: &Aliases) -> bool {
    let classes: BTreeSet<String> = visit.ancestors.iter().filter(|a| a.kind == "classdef").filter_map(|class| defined_name(class)).collect();
    if classes.is_empty() {
        return false;
    }
    let enclosing = Enclosing { classes, firsts: first_parameters(&visit.ancestors), ancestors: &visit.ancestors, aliases };
    if narrowed(visit, receiver, &enclosing.classes) {
        return true;
    }
    match binding(root, &visit.ancestors, receiver) {
        Some(bound) => enclosing.holds_own(&bound, visit.node.span.start_offset()),
        // no statement binds it but the class definition itself
        None => enclosing.classes.contains(receiver),
    }
}

/// The first parameter of each function around the place that stands directly in a class.
fn first_parameters(ancestors: &[&SyntaxNode]) -> BTreeSet<String> {
    ancestors
        .iter()
        .enumerate()
        .filter(|(at, node)| node.kind == "funcdef" && is_method(&ancestors[..*at]))
        .filter_map(|(_, function)| {
            let all = words(function);
            let open = all.iter().position(|word| word == "(")?;
            all.get(open + 1).cloned()
        })
        .collect()
}

/// Whether the nearest definition above is a class.
fn is_method(above: &[&SyntaxNode]) -> bool {
    above.iter().rev().find(|a| matches!(a.kind.as_str(), "classdef" | "funcdef")).is_some_and(|a| a.kind == "classdef")
}

impl Enclosing<'_> {
    /// Whether every way the name is bound gives an object of the class at the offset `place`.
    fn holds_own(&self, bound: &Bound<'_>, place: usize) -> bool {
        if bound.other || !bound.unpacked.is_empty() {
            return false;
        }
        let built = bound.values.iter().all(|value| self.builds_own(unwrap(value)));
        if let Some(parameter) = bound.parameter {
            let annotated = parameter.annotation.is_some_and(|written| self.names_own(written));
            // a parameter assigned anew, on every path, before the place
            let replaced = bound.assigned_first.is_some_and(|offset| offset < place);
            return built && (annotated || replaced);
        }
        if !bound.annotations.is_empty() {
            return bound.annotations.iter().all(|written| self.names_own(written));
        }
        !bound.values.is_empty() && built
    }

    /// Whether an annotation names an enclosing class: `Name`, `'Name'`, `Name | None`,
    /// `Optional[Name]` or `typing.Self`.
    fn names_own(&self, annotation: &SyntaxNode) -> bool {
        let written: String = words(annotation).concat().chars().filter(|c| !matches!(c, '"' | '\'') && !c.is_whitespace()).collect();
        let named: Vec<&str> = written
            .split('|')
            .filter(|part| *part != "None")
            .map(|part| {
                let optional = part.strip_prefix("Optional[").or_else(|| part.strip_prefix("typing.Optional["));
                let part = optional.and_then(|inner| inner.strip_suffix(']')).unwrap_or(part);
                part.split('[').next().unwrap_or_default()
            })
            .collect();
        !named.is_empty() && named.iter().all(|name| self.classes.contains(*name) || self.is_self_type(name))
    }

    fn is_self_type(&self, name: &str) -> bool {
        let mut path = name.splitn(2, '.');
        let head = path.next().unwrap_or_default();
        let resolved = self.aliases.get(head).map(|target| path.next().map_or_else(|| target.clone(), |rest| format!("{target}.{rest}")));
        matches!(resolved.as_deref(), Some("typing.Self" | "typing_extensions.Self"))
    }

    /// Whether the value is an object of an enclosing class: `Name()`, `cls()`, `type(self)()`,
    /// `self.__class__()` or `__new__` of the class.
    fn builds_own(&self, value: &SyntaxNode) -> bool {
        let [atom, trailers @ ..] = value.children.as_slice() else { return false };
        let Some(last) = trailers.last() else { return false };
        if value.kind != "atom_expr" || !opens(last, "(") {
            return false;
        }
        let name = plain_name(atom).map(identifier).unwrap_or_default();
        match trailers {
            [_] => self.classes.contains(&name) || (name == "cls" && self.is_first_of_method(&name)),
            [subscript, _] if opens(subscript, "[") => self.classes.contains(&name),
            [argument, _] if name == "type" && opens(argument, "(") => {
                matches!(words(argument).as_slice(), [_, first, _] if self.is_first_of_method(first))
            }
            [member, _] if words(member) == [".", "__class__"] => self.is_first_of_method(&name),
            [.., member, call] => words(member) == [".", "__new__"] && self.passes_own(call),
            [] => false,
        }
    }

    /// Whether the first argument of the call is an enclosing class or the first parameter of one
    /// of its methods, as in `object.__new__(cls)`.
    fn passes_own(&self, call: &SyntaxNode) -> bool {
        words(call).get(1).is_some_and(|first| self.classes.contains(first) || self.firsts.contains(first))
    }

    /// Whether `name` is the first parameter of a method around the place and is not assigned anew.
    fn is_first_of_method(&self, name: &str) -> bool {
        let assigned = self.ancestors.iter().filter(|a| a.kind == "funcdef").any(|function| assigned_names(function).contains(name));
        self.firsts.contains(name) && !assigned
    }
}

fn opens(trailer: &SyntaxNode, token: &str) -> bool {
    trailer.children.first().map_or("", text) == token
}
