//! Singletons with more than one way to their instance.
use crate::domain::checks::node_readers::{only, modifier_words};
use crate::domain::checks::jsyntax::name_of;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{Find, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Whether every constructor of the class is private, which makes it a singleton and not a factory with overloads.
fn only_private_constructors(class: &SyntaxNode) -> bool {
    let holders = members::body(class).map(members::members).unwrap_or_default();
    let constructors: Vec<&&SyntaxNode> = holders.iter().filter(|h| members::declaration_of(h).kind == members::CONSTRUCTOR).collect();
    !constructors.is_empty() && constructors.iter().all(|h| modifier_words(h).iter().any(|m| m == "private"))
}

/// A second and later `getInstance` method of a class whose constructors are all private.
pub const SINGLE_METHOD_SINGLETON: Find = |root, _| {
    only("classDeclaration", root)
        .into_iter()
        .filter(|class| only_private_constructors(class))
        .flat_map(|class| {
            let methods: Vec<&SyntaxNode> = members::body(class)
                .map(members::members)
                .unwrap_or_default()
                .into_iter()
                .map(members::declaration_of)
                .filter(|d| d.kind == members::METHOD && name_of(d) == "getInstance")
                .collect();
            methods
                .into_iter()
                .skip(1)
                .map(|m| Hit::at(m.span))
                .collect::<Vec<_>>()
        })
        .collect()
};
