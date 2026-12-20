//! Checks on methods that redeclare or override what a type already has, read from the type facts:
//! an override that is more accessible than the method it overrides, and an abstract method that an
//! interface of the class already declares. A type the resolver cannot read is not reported.
use super::jnodes::{holder_modifiers, kid, members_of, modifiers, name, parameter_types};
use super::support::TypedFind;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::types::{Accessibility, FactKind, TypeKind};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

/// How visible each level of accessibility is, from the narrowest to the widest.
const INTERNAL_RANK: u8 = 1;
const PROTECTED_RANK: u8 = 2;
const PUBLIC_RANK: u8 = 3;

const METHOD: &str = "methodDeclaration";
const CLASS: &str = "classDeclaration";
const ROOT_METHODS: [&str; 3] = ["toString", "hashCode", "equals"];

/// What the widened-override check reads.
#[must_use]
pub fn widened_need() -> FactNeed {
    FactNeed::of(&[METHOD], &[FactKind::Overrides])
}

/// What the useless-abstract check reads.
#[must_use]
pub fn useless_need() -> FactNeed {
    FactNeed::of(&[CLASS], &[FactKind::Members])
}

fn rank(access: Accessibility) -> u8 {
    match access {
        Accessibility::Public => PUBLIC_RANK,
        Accessibility::Protected | Accessibility::ProtectedInternal => PROTECTED_RANK,
        Accessibility::Internal | Accessibility::PrivateProtected => INTERNAL_RANK,
        Accessibility::Private => 0,
    }
}

fn written_rank(written: &[String]) -> Option<u8> {
    let has = |word: &str| written.iter().any(|w| w == word);
    if has("private") || has("static") {
        None
    } else if has("public") {
        Some(PUBLIC_RANK)
    } else {
        Some(if has("protected") { PROTECTED_RANK } else { INTERNAL_RANK })
    }
}

/// A method of a class that is more accessible than every method it overrides.
pub fn widened_override() -> TypedFind {
    Box::new(|root, types| {
        let mut found: Vec<Span> = Vec::new();
        for visit in visits(root, &|k| k == METHOD) {
            let in_class = visit.ancestors.iter().rev().find(|a| a.kind.ends_with("Declaration") && a.kind != "memberDeclaration" && a.kind != "classBodyDeclaration").is_some_and(|a| a.kind == CLASS);
            let Some(own) = written_rank(&modifiers(&visit)).filter(|_| in_class) else { continue };
            let overridden: Vec<u8> = types.at(&visit.node.span).overrides.iter().filter_map(|t| t.accessibility).map(rank).collect();
            if overridden.iter().max().is_some_and(|&widest| own > widest) {
                found.push(kid(visit.node, "identifier").unwrap_or(visit.node).span);
            }
        }
        found
    })
}

/// An abstract method of an abstract class that an interface of the class already declares with
/// the same parameters and result.
pub fn useless_abstract() -> TypedFind {
    Box::new(|root, types| {
        let mut found: Vec<Span> = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let Some(members) = types.members_of(&visit.node.span) else { continue };
            let from_interface = |declaring: &str| {
                members.ancestors.iter().zip(&members.ancestor_kinds).any(|(a, k)| a.name == declaring && *k == TypeKind::Interface)
            };
            for member in members_of(visit.node).into_iter().filter(|m| m.node.kind == METHOD) {
                let method = member.node;
                let written = name(method);
                let written_modifiers = holder_modifiers(member.holder);
                let abstract_only = written_modifiers.iter().any(|m| m == "abstract") && !written_modifiers.iter().any(|m| m.starts_with('@'));
                let own: Vec<_> = members.methods.iter().filter(|m| m.name == written && m.parameters.len() == parameter_types(method).len()).collect();
                if ROOT_METHODS.contains(&written.as_str()) || !abstract_only || own.len() != 1 {
                    continue;
                }
                let redundant = members.inherited_methods.iter().any(|m| {
                    m.name == written
                        && m.is_abstract == Some(true)
                        && m.parameters == own[0].parameters
                        && m.return_type.is_some()
                        && m.return_type == own[0].return_type
                        && m.declaring_type.as_ref().is_some_and(|d| from_interface(&d.name))
                });
                if redundant {
                    found.push(kid(method, "identifier").unwrap_or(method).span);
                }
            }
        }
        found
    })
}
