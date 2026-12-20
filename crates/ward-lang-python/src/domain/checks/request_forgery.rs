//! A request library call whose address comes from the `request` of a web framework, left alone in
//! an httpx event hook, where `request` is the outgoing request.
use super::django_settings::shapes;
use super::helpers::of_kinds;
use super::resolution::{enclosing_function_name, has_parameter, imports_package, lambda_has_parameter};
use super::support::Hit;
use crate::domain::summary::origins::Origins;
use crate::domain::syntax::is_identifier;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Shape, Visit, leaves, text};

const FROM_REQUEST: &str = "(| (atom_expr #request (trailer '.' #args|GET|POST|form|values|json|data|files|cookies|headers) ..) (expr .. (^ (atom_expr #request (trailer '.' #args|GET|POST|form|values|json|data|files|cookies|headers) ..)) ..) (arglist (| (atom_expr #request (trailer '.' #args|GET|POST|form|values|json|data|files|cookies|headers) ..) (expr .. (^ (atom_expr #request (trailer '.' #args|GET|POST|form|values|json|data|files|cookies|headers) ..)) ..)) ',' ..))";

static FORWARDING: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        &format!("(atom_expr #requests|httpx (trailer '.' _) (trailer '(' {FROM_REQUEST} ..) ..)"),
        &format!("(atom_expr #urllib (trailer '.' #request) (trailer '.' #urlopen) (trailer '(' {FROM_REQUEST} ..) ..)"),
        &format!("(atom_expr #urlopen (trailer '(' {FROM_REQUEST} ..) ..)"),
    ])
});

const EVENT_HOOKS: &str = "event_hooks";

/// The identifiers a node writes after its first one, the object it works on.
fn names_after_root(node: &SyntaxNode) -> impl Iterator<Item = String> {
    leaves(node).into_iter().skip(1).map(text).filter(|word| is_identifier(word))
}

/// The names that reach the event hooks of an httpx client: those a statement that sets or reads
/// `event_hooks` mentions, and, through the variables among them, those the statements that fill
/// the variables mention (`hooks = {"request": [log]}`, `hooks["request"].append(log)`).
struct Hooks(BTreeSet<String>);

impl Hooks {
    fn of(root: &SyntaxNode, origins: &Origins) -> Self {
        let mut names: BTreeSet<String> = of_kinds(root, &["expr_stmt", "atom_expr"])
            .iter()
            .filter(|visit| leaves(visit.node).into_iter().any(|leaf| text(leaf) == EVENT_HOOKS))
            .flat_map(|visit| names_after_root(visit.node))
            .collect();
        let statements = of_kinds(root, &["expr_stmt"]);
        loop {
            let known = names.len();
            for visit in &statements {
                names.extend(Self::filled(visit.node, &names, origins));
            }
            if names.len() == known {
                return Self(names);
            }
        }
    }

    /// The names a statement adds when it starts with a variable of `names`.
    fn filled(statement: &SyntaxNode, names: &BTreeSet<String>, origins: &Origins) -> Vec<String> {
        let first = leaves(statement).first().map(|leaf| text(leaf)).unwrap_or_default();
        if names.contains(&first) && !origins.is_imported(&first) {
            return names_after_root(statement).collect();
        }
        Vec::new()
    }

    fn holds(&self, name: &str) -> bool {
        self.0.contains(name)
    }

    /// Whether the visit is in a function an event hook runs, with the outgoing `request`.
    fn in_function(&self, visit: &Visit<'_>) -> bool {
        has_parameter(visit, "request") && enclosing_function_name(visit).is_some_and(|name| self.holds(&name))
    }

    /// Whether the visit is in a lambda with the parameter `request` that fills the event hooks.
    fn in_lambda(&self, visit: &Visit<'_>) -> bool {
        let Some(at) = visit.ancestors.iter().rposition(|a| a.kind == "lambdef") else { return false };
        lambda_has_parameter(visit.ancestors[at], "request")
            && visit.ancestors[..at].iter().any(|outer| self.fills(outer))
    }

    /// Whether the node sets an `event_hooks` argument or assigns to a variable of the hooks.
    fn fills(&self, node: &SyntaxNode) -> bool {
        let first = leaves(node).first().map(|leaf| text(leaf)).unwrap_or_default();
        match node.kind.as_str() {
            "argument" => first == EVENT_HOOKS,
            "expr_stmt" => self.holds(&first) || leaves(node).into_iter().any(|leaf| text(leaf) == EVENT_HOOKS),
            _ => false,
        }
    }

    fn contain(&self, visit: &Visit<'_>) -> bool {
        self.in_function(visit) || self.in_lambda(visit)
    }
}

/// A request library call whose address comes straight from the `request` of a web framework.
#[must_use]
pub fn server_side_request_forgery(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let hooks = if imports_package(root, "httpx") {
        Hooks::of(root, &Origins::of(root))
    } else {
        Hooks(BTreeSet::new())
    };
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| FORWARDING.iter().any(|shape| shape.matches(visit.node)) && !hooks.contain(visit))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
