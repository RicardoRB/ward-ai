//! A default method of a `@FunctionalInterface` that overrides the single method of a
//! functional superinterface and does more than pass the call on.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::jsyntax::{annotations_of, name_of};
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const FUNCTIONAL: &str = "FunctionalInterface";
const OBJECT_METHODS: [&str; 3] = ["equals", "hashCode", "toString"];
const HOLDERS: [&str; 3] = ["typeDeclaration", "classBodyDeclaration", "interfaceBodyDeclaration"];

struct Sam {
    name: String,
    arity: usize,
}

/// What `functional-interface-method-changed` reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[
            "interfaceMethodDeclaration",
            "interfaceMemberDeclaration",
            "interfaceBodyDeclaration",
            "typeType",
            "expression",
        ],
        &[FactKind::Overrides, FactKind::Members, FactKind::Type, FactKind::Call],
    )
}

/// The default methods that change the behavior of the single method they override.
pub fn functional_interface_method_changed() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == "interfaceDeclaration")
            .into_iter()
            .filter(|visit| {
                visit
                    .ancestors
                    .iter()
                    .rfind(|a| HOLDERS.contains(&a.kind.as_str()))
                    .is_some_and(|holder| annotations_of(holder).contains(FUNCTIONAL))
            })
            .flat_map(|visit| in_interface(visit.node, types))
            .collect()
    })
}

fn in_interface(declaration: &SyntaxNode, types: &UnitTypeFacts) -> Vec<ward_analysis_api::domain::ir::Span> {
    let supers = functional_supers(declaration, types);
    let Some(sam) = only_sam(declaration).filter(|_| !supers.is_empty()) else {
        return Vec::new();
    };
    let own = name_of(declaration);
    methods(declaration)
        .into_iter()
        .filter(|method| modifiers(method).contains("default"))
        .filter(|method| overrides_sam(method, &supers, types))
        .filter(|method| !preserves(method, &own, &sam, types))
        .map(|method| method.span)
        .collect()
}

fn methods(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    kid(declaration, "interfaceBody")
        .map(|body| {
            kids(body, "interfaceBodyDeclaration")
                .into_iter()
                .flat_map(|entry| kids(entry, "interfaceMemberDeclaration"))
                .flat_map(|member| kids(member, "interfaceMethodDeclaration"))
                .collect()
        })
        .unwrap_or_default()
}

fn modifiers(method: &SyntaxNode) -> BTreeSet<String> {
    kids(method, "interfaceMethodModifier").into_iter().map(text).collect()
}

fn common(method: &SyntaxNode) -> &SyntaxNode {
    kid(method, "interfaceCommonBodyDeclaration").unwrap_or(method)
}

fn only_sam(declaration: &SyntaxNode) -> Option<Sam> {
    let abstracts: Vec<Sam> = methods(declaration)
        .into_iter()
        .filter(|m| {
            let own = modifiers(m);
            !["default", "static", "private"].iter().any(|word| own.contains(*word))
        })
        .map(|m| Sam {
            name: crate::domain::checks::jnodes::name(common(m)),
            arity: all_descendants(common(m))
                .iter()
                .filter(|node| node.kind == "formalParameter")
                .count(),
        })
        .collect();
    let [sam] = <[Sam; 1]>::try_from(abstracts).ok()?;
    Some(sam)
}

fn functional_supers(declaration: &SyntaxNode, types: &UnitTypeFacts) -> BTreeSet<String> {
    let listed = kid(declaration, "typeList");
    all_descendants(declaration)
        .into_iter()
        .filter(|ty| ty.kind == "typeType")
        .filter(|ty| listed.is_some_and(|list| list.children.iter().any(|c| c.span == ty.span)))
        .filter(|ty| {
            types.members_of(&ty.span).is_some_and(|members| {
                members.annotations.iter().any(|a| a.ends_with(&format!(".{FUNCTIONAL}")))
            })
        })
        .filter_map(|ty| types.type_of(&ty.span).map(|found| found.name.clone()))
        .collect()
}

fn overrides_sam(method: &SyntaxNode, supers: &BTreeSet<String>, types: &UnitTypeFacts) -> bool {
    types.at(&method.span).more.overrides.iter().any(|target| {
        target
            .declaring_type
            .as_ref()
            .is_some_and(|owner| supers.contains(&owner.name))
            && target.is_abstract == Some(true)
            && !OBJECT_METHODS.contains(&target.name.as_str())
    })
}

fn statements_at_depth_one(method: &SyntaxNode) -> Vec<&SyntaxNode> {
    let all = all_descendants(method);
    let blocks: Vec<&&SyntaxNode> = all.iter().filter(|n| n.kind == "block").collect();
    all.iter()
        .filter(|n| n.kind == "blockStatement")
        .filter(|statement| {
            blocks
                .iter()
                .filter(|b| {
                    b.span.start_offset() <= statement.span.start_offset()
                        && b.span.end_offset() >= statement.span.end_offset()
                })
                .count()
                == 1
        })
        .copied()
        .collect()
}

fn preserves(method: &SyntaxNode, own: &str, sam: &Sam, types: &UnitTypeFacts) -> bool {
    let statements = statements_at_depth_one(method);
    let boxed_void = kid(common(method), "typeTypeOrVoid").is_some_and(|ty| text(ty).ends_with("Void"));
    if boxed_void {
        return statements.len() == 2
            && calls_sam(statements[0], own, sam, types)
            && text(statements[1]) == "returnnull;";
    }
    statements.len() == 1 && calls_sam(statements[0], own, sam, types)
}

/// The value of a cast that only widens its type, which leaves the value and the behavior as they
/// are; any other expression as it is.
fn upcast_value<'a>(expression: &'a SyntaxNode, types: &UnitTypeFacts) -> &'a SyntaxNode {
    let [open, ty, close, value] = expression.children.as_slice() else {
        return expression;
    };
    let cast = open.kind == "'('" && ty.kind == "typeType" && close.kind == "')'";
    let widens = cast
        && types.type_of(&expression.span).is_some_and(|to| {
            to.name == "java.lang.Object" && to.array_depth == 0
                || types.type_of(&value.span).is_some_and(|from| from.name == to.name && from.array_depth == to.array_depth)
                || to.array_depth == 0
                && types.members_of(&value.span).is_some_and(|members| members.ancestors.iter().any(|a| a.name == to.name))
        });
    if widens { value } else { expression }
}

fn calls_sam(statement: &SyntaxNode, own: &str, sam: &Sam, types: &UnitTypeFacts) -> bool {
    all_descendants(statement)
        .into_iter()
        .find(|node| node.kind == "expression")
        .map(|expression| upcast_value(expression, types))
        .and_then(|expression| types.call_target(&expression.span))
        .is_some_and(|target| {
            target.name == sam.name
                && target.parameters.len() == sam.arity
                && target.declaring_type.as_ref().is_some_and(|owner| {
                    owner.name.rsplit(['.', '$']).next().unwrap_or(&owner.name) == own
                })
        })
}
