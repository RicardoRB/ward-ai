//! A type test whose branch raises something other than `TypeError`. A test for a sentinel, an
//! empty class of the file that the module instantiates, is a test for a missing argument.
use super::django_settings::shapes;
use super::helpers::{module_definitions, of_kinds};
use super::support::Hit;
use crate::domain::syntax::{elements, identifier, leaves, plain_name, unwrap, words};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::Shape;

static RAISES_ANOTHER: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        "(if_stmt 'if' (| (atom_expr #isinstance|issubclass|callable (trailer '(' ..)) (not_test 'not' (atom_expr #isinstance|issubclass|callable (trailer '(' ..)))) ':' (block NEWLINE INDENT (simple_stmts (raise_stmt 'raise' (| (atom_expr !#TypeError (trailer '(' ..)) NAME/^(?!TypeError$)/)) NEWLINE) DEDENT) ..)",
    ])
});

/// The methods a sentinel class may define and still hold no data.
const DISPLAY_METHODS: [&str; 4] = ["__repr__", "__str__", "__bool__", "__reduce__"];

/// An `if` on a type test that raises another exception than `TypeError`.
pub fn type_check_without_type_error(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let sentinels = sentinels(root);
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .filter(|visit| {
            RAISES_ANOTHER.iter().any(|shape| shape.matches(visit.node)) && !tests_sentinel(&visit.node.children[1], &sentinels)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// Whether the condition is `isinstance(value, Sentinel)`, negated or not.
fn tests_sentinel(condition: &SyntaxNode, sentinels: &BTreeSet<String>) -> bool {
    let mut test = unwrap(condition);
    if test.kind == "not_test" && test.children.len() == 2 {
        test = unwrap(&test.children[1]);
    }
    let [callee, call] = test.children.as_slice() else { return false };
    if plain_name(callee).map(identifier).as_deref() != Some("isinstance") {
        return false;
    }
    let Some(arguments) = call.children.get(1).filter(|inside| inside.kind == "arglist") else { return false };
    let [_, classes] = elements(arguments)[..] else { return false };
    named(classes).is_some_and(|names| names.iter().all(|name| sentinels.contains(name)))
}

/// The names of `Name` or `(Name, Other)`.
fn named(classes: &SyntaxNode) -> Option<Vec<String>> {
    let words = words(classes);
    let inside: Vec<String> = words.into_iter().filter(|word| !matches!(word.as_str(), "(" | ")" | ",")).collect();
    (!inside.is_empty()).then_some(inside)
}

/// The empty classes of the module that a module statement builds an object of.
fn sentinels(root: &SyntaxNode) -> BTreeSet<String> {
    let built = built_at_module_level(root);
    module_definitions(root)
        .into_iter()
        .filter(|(name, definition)| built.contains(name) && definition.kind == "classdef" && is_empty_class(definition))
        .map(|(name, _)| name)
        .collect()
}

/// The names called without arguments as the value of a module statement, as `NAME = Name()`.
fn built_at_module_level(root: &SyntaxNode) -> BTreeSet<String> {
    super::bodies::own_scope(root, &["expr_stmt"])
        .into_iter()
        .filter_map(|statement| match words(super::helpers::binding_value(statement)).as_slice() {
            [name, open, close] if open == "(" && close == ")" => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// Whether the class has no base but `object` and holds no data: only `pass`, `...`, a docstring,
/// `__slots__ = ()` or a method that shows it.
fn is_empty_class(class: &SyntaxNode) -> bool {
    let head: Vec<String> = words(class).into_iter().skip(2).take_while(|word| word != ":").collect();
    let plain = matches!(head.concat().as_str(), "" | "()" | "(object)");
    plain && class.children.last().is_some_and(|body| leaves(body).into_iter().all(holds_nothing))
}

fn holds_nothing(statement: &SyntaxNode) -> bool {
    if statement.kind == "funcdef" {
        return statement.children.get(1).is_some_and(|name| DISPLAY_METHODS.contains(&identifier(name).as_str()));
    }
    match words(statement).as_slice() {
        // `pass`, `...` or a docstring
        [only] => only == "pass" || only == "..." || only.starts_with(['"', '\'']),
        words => words.concat() == "__slots__=()",
    }
}
