//! The order of overloads.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};

fn skip(kinds: &[&str]) -> BTreeSet<String> {
    kinds.iter().map(|k| (*k).to_owned()).collect()
}

const METHODS: [&str; 4] = [
    "methodDeclaration",
    "genericMethodDeclaration",
    "interfaceMethodDeclaration",
    "genericInterfaceMethodDeclaration",
];

fn method_of_member<'a>(
    member: &'a SyntaxNode,
    not_entered: &BTreeSet<String>,
) -> Option<&'a SyntaxNode> {
    METHODS
        .iter()
        .find_map(|kind| first_descendant(member, kind, not_entered))
}

/// What the order of overloads must also respect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadOrder {
    /// Overloads stay together.
    Grouped,
    /// Overloads stay together and never follow a longer one.
    ByArity,
}

/// A method declared apart from its overloads, or (with `ByArity`) after a longer overload.
pub fn overload_methods_declaration_order(order: OverloadOrder) -> FindBoxed {
    Box::new(move |root, _| {
        let not_entered = skip(&["block", "classBody", "interfaceBody", "enumBodyDeclarations", "recordBody"]);
        let name_skipped = skip(&[
            "typeTypeOrVoid",
            "typeType",
            "typeParameters",
            "formalParameters",
            "annotation",
        ]);
        let mut found = Vec::new();
        for visit in visits(root, &|k| k == "classBody" || k == "interfaceBody") {
            let mut earlier: BTreeSet<String> = BTreeSet::new();
            let mut previous: Option<(String, usize)> = None;
            for member in &visit.node.children {
                let Some(method) = method_of_member(member, &not_entered) else {
                    continue;
                };
                let method_name = first_descendant(method, "identifier", &name_skipped)
                    .map(text)
                    .unwrap_or_default();
                let arity =
                    first_descendant(method, "formalParameters", &not_entered).map_or(0, |f| {
                        all_descendants(f)
                            .iter()
                            .filter(|n| n.kind == "formalParameter")
                            .count()
                    });
                let overload = previous.as_ref().is_some_and(|(p, _)| *p == method_name);
                let smaller = previous.as_ref().is_some_and(|(_, a)| arity < *a);
                if (!overload && earlier.contains(&method_name))
                    || (overload && order == OverloadOrder::ByArity && smaller)
                {
                    found.push(Hit::at(member.span));
                }
                earlier.insert(method_name.clone());
                previous = Some((method_name, arity));
            }
        }
        found
    })
}
