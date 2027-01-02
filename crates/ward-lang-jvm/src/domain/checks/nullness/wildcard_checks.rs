//! The `? super T` argument whose bound may not satisfy the bound of the type parameter, where
//! the code stores `null` into a value of that type.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::jsyntax::name_of;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const TYPE_TYPE: &str = "typeType";
const NULL: &str = "null";
const BOUNDED: usize = 3;
const CAST_PARTS: usize = 4;
const CAST_OPERAND: usize = 3;
const VISITED: [&str; 5] = [
    "fieldDeclaration",
    "localVariableDeclaration",
    "classDeclaration",
    "statement",
    "expression",
];

struct Wildcards {
    bounds: BTreeMap<String, Vec<String>>,
    unbounded: BTreeSet<String>,
    variables: BTreeSet<String>,
}

fn bound_of(parameter: &SyntaxNode) -> String {
    parameter.child("typeBound").map(text).unwrap_or_default()
}

impl Wildcards {
    fn read(root: &SyntaxNode) -> Self {
        let mut bounded = BTreeSet::new();
        let mut found = Self {
            bounds: BTreeMap::new(),
            unbounded: BTreeSet::new(),
            variables: BTreeSet::new(),
        };
        for node in all_descendants(root) {
            if node.kind == "typeParameter" {
                let name = name_of(node);
                found.variables.insert(name.clone());
                if bound_of(node).is_empty() {
                    found.unbounded.insert(name);
                } else {
                    bounded.insert(name);
                }
            }
            if ["classDeclaration", "interfaceDeclaration", "recordDeclaration"]
                .contains(&node.kind.as_str())
            {
                found.bounds.insert(name_of(node), parameter_bounds(node));
            }
        }
        found.unbounded.retain(|name| !bounded.contains(name));
        found
    }

    fn unsafe_type(&self, ty: &SyntaxNode) -> bool {
        all_descendants(ty)
            .into_iter()
            .filter(|node| node.kind == "classType")
            .any(|node| self.unsafe_arguments(node))
    }

    fn unsafe_arguments(&self, ty: &SyntaxNode) -> bool {
        let declared = ty.child("typeIdentifier")
            .and_then(|id| self.bounds.get(&text(id)))
            .map_or(&[][..], Vec::as_slice);
        let arguments = ty.child("typeArguments")
            .map(|list| kids(list, "typeArgument"))
            .unwrap_or_default();
        arguments
            .iter()
            .zip(declared)
            .any(|(argument, bound)| self.unsafe_argument(argument, bound))
    }

    fn unsafe_argument(&self, argument: &SyntaxNode, bound: &str) -> bool {
        let parts = &argument.children;
        parts.len() == BOUNDED
            && text(&parts[1]) == "super"
            && parts[2].kind == TYPE_TYPE
            && self.unbounded.contains(&text(&parts[2]))
            && !bound.is_empty()
            && !bound.ends_with("Object")
            && !self.variables.contains(bound)
    }
}

fn parameter_bounds(declaration: &SyntaxNode) -> Vec<String> {
    declaration.child("typeParameters")
        .map(|list| kids(list, "typeParameter").into_iter().map(bound_of).collect())
        .unwrap_or_default()
}

/// A `null` stored in a value whose type has an unsafe wildcard argument.
pub fn unsafe_wildcard() -> FindBoxed {
    Box::new(|root, _| {
        let wildcards = Wildcards::read(root);
        visits(root, &|kind| VISITED.contains(&kind))
            .iter()
            .flat_map(|visit| look(visit, &wildcards))
            .collect()
    })
}

fn look(visit: &Visit<'_>, wildcards: &Wildcards) -> Vec<Hit> {
    match visit.node.kind.as_str() {
        "fieldDeclaration" | "localVariableDeclaration" => declaration(visit.node, wildcards),
        "classDeclaration" => supertypes(visit.node, wildcards),
        "statement" => returned(visit, wildcards),
        _ => cast(visit.node, wildcards),
    }
}

fn declaration(node: &SyntaxNode, wildcards: &Wildcards) -> Vec<Hit> {
    let Some(ty) = node.child(TYPE_TYPE).filter(|ty| wildcards.unsafe_type(ty)) else {
        return Vec::new();
    };
    all_descendants(node)
        .into_iter()
        .filter(|declarator| declarator.kind == "variableDeclarator")
        .filter_map(|declarator| match initializer(declarator) {
            Some(value) => (text(value) == NULL).then(|| Hit::at(value.span)),
            None => (node.kind == "fieldDeclaration").then(|| Hit::at(ty.span)),
        })
        .collect()
}

fn initializer(declarator: &SyntaxNode) -> Option<&SyntaxNode> {
    declarator.child("variableInitializer").and_then(|init| init.child("expression"))
}

fn supertypes(node: &SyntaxNode, wildcards: &Wildcards) -> Vec<Hit> {
    node.children
        .iter()
        .flat_map(|child| {
            if child.kind == "typeList" {
                child.children.iter().collect::<Vec<_>>()
            } else {
                vec![child]
            }
        })
        .filter(|child| child.kind == TYPE_TYPE && wildcards.unsafe_type(child))
        .map(|child| Hit::at(child.span))
        .collect()
}

fn returned(visit: &Visit<'_>, wildcards: &Wildcards) -> Vec<Hit> {
    let parts = &visit.node.children;
    if parts.len() < 2 || text(&parts[0]) != "return" || text(&parts[1]) != NULL {
        return Vec::new();
    }
    let unsafe_return = visit
        .ancestors
        .iter()
        .rfind(|ancestor| ancestor.kind == "methodDeclaration")
        .and_then(|method| method.child("typeTypeOrVoid"))
        .and_then(|returns| returns.child(TYPE_TYPE))
        .is_some_and(|ty| wildcards.unsafe_type(ty));
    if unsafe_return {
        vec![Hit::at(parts[1].span)]
    } else {
        Vec::new()
    }
}

fn cast(node: &SyntaxNode, wildcards: &Wildcards) -> Vec<Hit> {
    let parts = &node.children;
    let unsafe_cast = parts.len() == CAST_PARTS
        && text(&parts[0]) == "("
        && parts[1].kind == TYPE_TYPE
        && text(&parts[CAST_OPERAND]) == NULL
        && wildcards.unsafe_type(&parts[1]);
    if unsafe_cast {
        vec![Hit::at(parts[CAST_OPERAND].span)]
    } else {
        Vec::new()
    }
}
