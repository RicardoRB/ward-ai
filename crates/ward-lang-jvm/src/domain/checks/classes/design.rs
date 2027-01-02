//! The members of a type body that the design checks compare, and the checks built on them.
use crate::domain::checks::jnodes::{annotation_simple_name, name};
use crate::domain::checks::jsyntax::{TYPE_KINDS, type_modifiers, types};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{COMMENT_KIND, Visit, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const BODY_WRAPPERS: [&str; 2] = ["classBodyDeclaration", "interfaceBodyDeclaration"];
const MEMBER_HOLDERS: [&str; 2] = ["memberDeclaration", "interfaceMemberDeclaration"];
const NOT_OVERRIDABLE: [&str; 4] = ["private", "static", "final", "abstract"];

/// A member of a type body: the modifiers that open it, its declaration and the Javadoc before it.
pub struct Member<'a> {
    /// Modifier texts, annotations as `@Name(...)`.
    pub modifiers: Vec<String>,
    /// The declaration, a generic one unwrapped.
    pub declaration: &'a SyntaxNode,
    /// The Javadoc comment right before the member, or empty.
    pub javadoc: String,
}

impl Member<'_> {
    fn has(&self, word: &str) -> bool {
        self.modifiers.iter().any(|m| m == word)
    }

    fn annotations(&self) -> BTreeSet<String> {
        self.modifiers
            .iter()
            .filter(|m| m.starts_with('@'))
            .map(|m| annotation_simple_name(m).to_owned())
            .collect()
    }
}

fn unwrap_generic(declaration: &SyntaxNode) -> &SyntaxNode {
    if declaration.kind.starts_with("generic") {
        declaration.children.last().unwrap_or(declaration)
    } else {
        declaration
    }
}

fn javadoc_before(children: &[SyntaxNode], index: usize) -> String {
    let Some(previous) = index
        .checked_sub(1)
        .map(|i| &children[i])
        .filter(|c| c.kind == COMMENT_KIND)
    else {
        return String::new();
    };
    previous
        .fields
        .get("text")
        .filter(|t| t.starts_with("/**"))
        .cloned()
        .unwrap_or_default()
}

/// The members of a class or interface body, without initializer blocks.
pub fn members(body: &SyntaxNode) -> Vec<Member<'_>> {
    let mut found = Vec::new();
    for (index, wrapper) in body.children.iter().enumerate() {
        if !BODY_WRAPPERS.contains(&wrapper.kind.as_str()) {
            continue;
        }
        let modifiers: Vec<String> = wrapper
            .children
            .iter()
            .filter(|c| matches!(c.kind.as_str(), "modifier" | "classOrInterfaceModifier"))
            .map(text)
            .collect();
        let javadoc = javadoc_before(&body.children, index);
        for holder in wrapper
            .children
            .iter()
            .filter(|c| MEMBER_HOLDERS.contains(&c.kind.as_str()))
        {
            for declaration in &holder.children {
                found.push(Member {
                    modifiers: modifiers.clone(),
                    declaration: unwrap_generic(declaration),
                    javadoc: javadoc.clone(),
                });
            }
        }
    }
    found
}

/// The class or interface body of a type declaration.
pub fn body(type_node: &SyntaxNode) -> Option<&SyntaxNode> {
    type_node
        .children
        .iter()
        .find(|c| c.kind == "classBody" || c.kind == "interfaceBody")
}

fn has_body(method: &SyntaxNode) -> bool {
    method
        .children
        .iter()
        .find(|c| c.kind == "methodBody")
        .is_some_and(|b| {
            let written: String = text(b).split_whitespace().collect();
            written.starts_with('{') && written != "{}"
        })
}

fn is_public_scope(visit: &Visit<'_>) -> bool {
    type_modifiers(visit).iter().any(|m| m == "public")
        && visit
            .ancestors
            .iter()
            .enumerate()
            .filter(|(_, a)| TYPE_KINDS.contains(&a.kind.as_str()))
            .all(|(i, a)| {
                type_modifiers(&Visit {
                    node: a,
                    ancestors: visit.ancestors[..i].to_vec(),
                })
                .iter()
                .any(|m| m == "public")
            })
}

/// An overridable method of a public non-final class without the required Javadoc.
pub fn design_for_extension(ignored: BTreeSet<String>, phrase: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in types(root)
            .into_iter()
            .filter(|v| v.node.kind == "classDeclaration")
        {
            if !is_public_scope(&visit) || type_modifiers(&visit).iter().any(|m| m == "final") {
                continue;
            }
            let Some(class_body) = body(visit.node) else {
                continue;
            };
            for member in members(class_body) {
                let method = member.declaration;
                let documented = !member.javadoc.is_empty() && phrase.is_match(&member.javadoc);
                let overridable = !NOT_OVERRIDABLE.iter().any(|w| member.has(w))
                    && has_body(method)
                    && member.annotations().is_disjoint(&ignored);
                if method.kind == "methodDeclaration" && overridable && !documented {
                    hits.push(Hit::with(method.span, name(method)));
                }
            }
        }
        hits
    })
}

fn is_concrete(member: &Member<'_>) -> bool {
    ["default", "static", "private"].iter().any(|w| {
        member.has(w)
            || all_descendants(member.declaration)
                .iter()
                .any(|n| n.kind == format!("'{w}'"))
    })
}

fn interface_of(wrapper: &SyntaxNode) -> Option<&SyntaxNode> {
    wrapper
        .children
        .iter()
        .find_map(|child| match child.kind.as_str() {
            "interfaceDeclaration" => Some(child),
            "memberDeclaration" => child
                .children
                .iter()
                .find(|c| c.kind == "interfaceDeclaration"),
            _ => None,
        })
}

fn annotated_functional(wrapper: &SyntaxNode) -> bool {
    wrapper
        .children
        .iter()
        .filter(|c| {
            !matches!(
                c.kind.as_str(),
                "interfaceDeclaration" | "memberDeclaration"
            )
        })
        .flat_map(|c| all_descendants(c))
        .any(|n| {
            n.kind == "annotation" && annotation_simple_name(&text(n)) == "FunctionalInterface"
        })
}

/// An interface with one abstract method that is not annotated `@FunctionalInterface`.
pub fn implicit_functional_interface() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| {
            matches!(k, "typeDeclaration" | "classBodyDeclaration")
        })
        .into_iter()
        .map(|v| v.node)
        .filter(|wrapper| !annotated_functional(wrapper))
        .filter_map(interface_of)
        .filter(|declaration| {
            let extends = declaration.children.iter().any(|c| text(c) == "extends");
            let abstract_methods = body(declaration).map_or(0, |b| {
                members(b)
                    .iter()
                    .filter(|m| {
                        matches!(
                            m.declaration.kind.as_str(),
                            "interfaceMethodDeclaration" | "genericInterfaceMethodDeclaration"
                        )
                    })
                    .filter(|m| !is_concrete(m))
                    .count()
            });
            !extends && abstract_methods == 1
        })
        .map(|declaration| Hit::at(declaration.span))
        .collect()
    })
}

/// Which public fields `visibility-modifier` allows.
pub struct PublicFields {
    /// A public final field is allowed.
    pub final_allowed: bool,
    /// A public field of an immutable type is allowed.
    pub immutable_allowed: bool,
}

/// Which field visibilities `visibility-modifier` allows.
pub struct FieldVisibility {
    /// The public fields that are allowed.
    pub public: PublicFields,
    /// A package-private field is allowed.
    pub package_allowed: bool,
    /// A protected field is allowed.
    pub protected_allowed: bool,
    /// Names that are always allowed.
    pub public_member: JavaRegex,
    /// Simple names of the annotations that exempt a field.
    pub ignored_annotations: BTreeSet<String>,
    /// Simple names of the types that count as immutable.
    pub immutable_types: BTreeSet<String>,
}

fn declared_names(field: &SyntaxNode) -> Vec<String> {
    all_descendants(field)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId" || n.kind == "constantDeclarator")
        .flat_map(|n| n.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect()
}

fn simple_type_text(field: &SyntaxNode) -> String {
    field
        .children
        .iter()
        .find(|c| c.kind == "typeType")
        .map(|c| {
            let written = text(c);
            let bare = written.split('<').next().unwrap_or(&written).to_owned();
            bare.rsplit('.').next().unwrap_or(&bare).to_owned()
        })
        .unwrap_or_default()
}

fn allowed(options: &FieldVisibility, member: &Member<'_>) -> bool {
    if member.has("private") {
        return true;
    }
    if member.has("public") {
        let kind = simple_type_text(member.declaration);
        return (options.public.final_allowed && member.has("final"))
            || (options.public.immutable_allowed
                && !kind.contains('[')
                && options.immutable_types.contains(&kind));
    }
    if member.has("protected") {
        return options.protected_allowed;
    }
    options.package_allowed
}

/// A field of a class whose visibility is wider than the options allow.
pub fn visibility_modifier(options: FieldVisibility) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in types(root)
            .into_iter()
            .filter(|v| v.node.kind == "classDeclaration")
        {
            let Some(class_body) = body(visit.node) else {
                continue;
            };
            for member in members(class_body) {
                let field = member.declaration;
                let constant = member.has("static") && member.has("final");
                let exempt = !member
                    .annotations()
                    .is_disjoint(&options.ignored_annotations);
                if field.kind != "fieldDeclaration" || constant || exempt {
                    continue;
                }
                for name in declared_names(field) {
                    if !allowed(&options, &member) && !options.public_member.is_match(&name) {
                        hits.push(Hit::with(field.span, name));
                    }
                }
            }
        }
        hits
    })
}
