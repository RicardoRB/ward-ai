//! A method that looks like an override but takes parameter types of the same names from other
//! packages, and a singleton that is cloneable only through a superclass. It reports nothing when
//! the member facts are unknown.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::classes::clone_refusal::refuses_to_clone;
use crate::domain::checks::jnodes::{kid, name};
use crate::domain::checks::jsyntax::{class_members, method_of};
use crate::domain::checks::finder_checks::{TypedFind, descendants};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, FactKind, TypeMembers, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const CLASS: &str = "classDeclaration";
const CLONEABLE: &str = "java.lang.Cloneable";
const SINGLETON: &str =
    "^class(\\w+)(?=[\\s\\S]*private\\1\\()(?=[\\s\\S]*static(?:final|volatile)*\\1\\w+[=;])";

/// What the check looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A method whose parameter types have the simple names but not the packages of an inherited
    /// one.
    WrongPackage,
    /// Like `WrongPackage`, but the class also declares the real override.
    WrongPackageIntentional,
    /// A singleton whose superclass, not the class itself, implements `Cloneable`.
    IndirectCloneable,
}

impl Mode {
    /// The mode written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "wrong-package" => Some(Self::WrongPackage),
            "wrong-package-intentional" => Some(Self::WrongPackageIntentional),
            "indirect-cloneable" => Some(Self::IndirectCloneable),
            _ => None,
        }
    }

    /// What the mode reads.
    #[must_use]
    pub fn need(self) -> FactNeed {
        if self == Self::IndirectCloneable {
            FactNeed::of(&[CLASS], &[FactKind::Members])
        } else {
            FactNeed::of(&[CLASS, "typeType"], &[FactKind::Members, FactKind::Type])
        }
    }
}

/// One method of a class: the declaration and the type nodes of its parameters.
struct Method<'a> {
    node: &'a SyntaxNode,
    parameters: Vec<&'a SyntaxNode>,
}

fn methods_of(class: &SyntaxNode) -> Vec<Method<'_>> {
    let Some(body) = kid(class, "classBody") else {
        return Vec::new();
    };
    class_members(body)
        .into_iter()
        .filter_map(method_of)
        .map(|node| Method {
            node,
            parameters: descendants(node, "formalParameter")
                .into_iter()
                .filter_map(|p| kid(p, "typeType"))
                .collect(),
        })
        .collect()
}

/// The finder of the `inherited-signature` check.
pub fn inherited_signature(mode: Mode) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == CLASS)
            .iter()
            .filter_map(|visit| {
                let members = types.members_of(&visit.node.span)?;
                Some(match mode {
                    Mode::IndirectCloneable => indirect_cloneable(visit.node, members),
                    _ => wrong_package(visit.node, members, types, mode),
                })
            })
            .flatten()
            .collect()
    })
}

fn declared_names(method: &Method<'_>, types: &UnitTypeFacts) -> Option<Vec<String>> {
    method
        .parameters
        .iter()
        .map(|node| types.type_of(&node.span).map(|t| t.name.clone()))
        .collect()
}

fn wrong_package(
    class: &SyntaxNode,
    members: &TypeMembers,
    types: &UnitTypeFacts,
    mode: Mode,
) -> Vec<Span> {
    let intentional = mode == Mode::WrongPackageIntentional;
    methods_of(class)
        .iter()
        .filter(|method| {
            let candidates: Vec<&CallTarget> = members
                .inherited_methods
                .iter()
                .filter(|m| m.name == name(method.node))
                .filter(|m| m.parameters.len() == method.parameters.len())
                .collect();
            let Some(declared) = declared_names(method, types) else {
                return false;
            };
            !candidates.is_empty()
                && candidates.iter().all(|c| !same(c, &declared, false))
                && candidates.iter().any(|c| same(c, &declared, true))
                && intentional == declares_override(class, method, &candidates, types)
        })
        .map(|method| method.node.span)
        .collect()
}

/// Whether the class has a second method of the name that does override a candidate.
fn declares_override(
    class: &SyntaxNode,
    method: &Method<'_>,
    candidates: &[&CallTarget],
    types: &UnitTypeFacts,
) -> bool {
    methods_of(class)
        .iter()
        .filter(|other| other.node.span != method.node.span)
        .filter(|other| name(other.node) == name(method.node))
        .filter(|other| other.parameters.len() == method.parameters.len())
        .filter_map(|other| declared_names(other, types))
        .any(|declared| candidates.iter().any(|c| same(c, &declared, false)))
}

fn same(target: &CallTarget, declared: &[String], simple_only: bool) -> bool {
    let simple = |written: &str| written.rsplit('.').next().unwrap_or(written).to_owned();
    target.parameters.iter().zip(declared).all(|(have, want)| {
        if simple_only {
            simple(&have.name) == simple(want)
        } else {
            have.name == *want
        }
    })
}

/// The text of a singleton class.
static SINGLETON_CLASS: LazyLock<Builtin> = LazyLock::new(|| Builtin::new(SINGLETON));

fn indirect_cloneable(class: &SyntaxNode, members: &TypeMembers) -> Vec<Span> {
    let written = text(class);
    let header = written.split('{').next().unwrap_or("");
    let inherits = members.ancestors.iter().any(|a| a.name == CLONEABLE);
    if inherits && !header.contains("Cloneable") && SINGLETON_CLASS.is_match(&written) && !refuses_to_clone(class) {
        vec![class.span]
    } else {
        Vec::new()
    }
}
