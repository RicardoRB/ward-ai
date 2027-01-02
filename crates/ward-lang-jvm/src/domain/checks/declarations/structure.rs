//! Java checks on how a type orders and groups its members, and on switch and label shape.
use crate::domain::checks::jnodes::{kids, members_of, name, simple_name};
use crate::domain::checks::jsyntax::{TYPE_KINDS, type_modifiers, types};
use crate::domain::checks::library_names::LocalClasses;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{COMMENT_KIND, first_descendant, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const STATEMENT: &str = "statement";
const SEMICOLON: &str = "';'";
const NOT_ENTERED: [&str; 5] = [
    "block",
    "classBody",
    "interfaceBody",
    "enumBodyDeclarations",
    "recordBody",
];

fn skip() -> BTreeSet<String> {
    NOT_ENTERED.into_iter().map(str::to_owned).collect()
}

fn has_child(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|c| c.kind == kind)
}

/// A label that no `break` or `continue` names.
pub fn unused_label() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .map(|v| v.node)
            .filter(|n| {
                n.children.len() >= 2
                    && n.children[0].kind == "identifier"
                    && n.children[n.children.len() - 1].kind == STATEMENT
            })
            .filter_map(|labeled| {
                let label = text(&labeled.children[0]);
                let used = all_descendants(labeled).into_iter().any(|node| {
                    (has_child(node, "'break'") || has_child(node, "'continue'"))
                        && node
                            .children
                            .iter()
                            .any(|c| c.kind == "identifier" && text(c) == label)
                });
                (!used).then(|| Hit::with(labeled.span, label))
            })
            .collect()
    })
}

fn labels(switch_node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &switch_node.children {
        if child.kind == "switchBlockStatementGroup" {
            found.extend(kids(child, "switchLabel"));
        } else if child.kind == "switchLabel" {
            found.push(child);
        }
    }
    found
}

/// The first `default` label that another label follows.
pub fn default_label_not_last() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .map(|v| v.node)
            .filter(|n| has_child(n, "'switch'"))
            .filter_map(|switch| {
                let all = labels(switch);
                let early = &all[..all.len().saturating_sub(1)];
                early
                    .iter()
                    .find(|l| has_child(l, "'default'"))
                    .map(|l| Hit::at(l.span))
            })
            .collect()
    })
}

/// A `switch` statement without a default, type or `null` label.
pub fn missing_switch_default() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .map(|v| v.node)
            .filter_map(|switch| {
                let keyword = switch.child("'switch'")?;
                let covered = labels(switch).into_iter().any(|l| {
                    text(l) == "casenull" || has_child(l, "'default'") || has_child(l, "typeType")
                });
                (!covered).then(|| Hit::at(keyword.span))
            })
            .collect()
    })
}

fn type_body(type_node: &SyntaxNode) -> Option<&SyntaxNode> {
    type_node
        .children
        .iter()
        .find(|c| c.kind == "classBody" || c.kind == "interfaceBody")
}

fn inner_type(wrapper: &SyntaxNode) -> Option<&SyntaxNode> {
    wrapper
        .children
        .iter()
        .filter(|c| c.kind == "memberDeclaration" || c.kind == "interfaceMemberDeclaration")
        .flat_map(|holder| holder.children.iter())
        .find(|d| TYPE_KINDS.contains(&d.kind.as_str()))
}

/// A member declared after an inner type.
pub fn inner_type_last() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in types(root) {
            let Some(body) = type_body(visit.node) else {
                continue;
            };
            let mut inner_name: Option<String> = None;
            for wrapper in body.children.iter().filter(|w| {
                w.kind == "classBodyDeclaration" || w.kind == "interfaceBodyDeclaration"
            }) {
                if text(wrapper) == ";" {
                    continue;
                }
                match (inner_type(wrapper), &inner_name) {
                    (Some(inner), _) => inner_name = Some(name(inner)),
                    (None, Some(known)) => hits.push(Hit::with(wrapper.span, known.clone())),
                    (None, None) => {}
                }
            }
        }
        hits
    })
}

fn is_field(member: &SyntaxNode) -> bool {
    member.kind == members::MEMBER
        && members::declaration(member).is_some_and(|d| d.kind == members::FIELD)
}

fn allowed_first(member: &SyntaxNode) -> bool {
    if member.kind != members::MEMBER {
        return true;
    }
    members::declaration(member).map_or_else(
        || has_child(member, "block") || has_child(member, SEMICOLON),
        |d| d.kind == members::FIELD || d.kind == "enumDeclaration",
    )
}

fn anonymous_initializer(member: &SyntaxNode) -> bool {
    let below = all_descendants(member);
    below
        .iter()
        .filter(|n| n.kind == "variableDeclarator")
        .count()
        == 1
        && below.iter().any(|n| n.kind == "'new'")
        && below.iter().any(|n| n.kind == "classBody")
}

/// A field declared after a method, constructor or nested type.
pub fn fields_at_start() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| k == "classBody" || k == "enumBodyDeclarations") {
            let mut at_start = true;
            for member in &body.node.children {
                at_start = at_start && allowed_first(member);
                if !at_start && is_field(member) && !anonymous_initializer(member) {
                    hits.push(Hit::at(member.span));
                }
            }
        }
        hits
    })
}

fn constructor_of(member: &SyntaxNode) -> Option<&SyntaxNode> {
    if member.kind == "compactConstructorDeclaration" {
        return Some(member);
    }
    first_descendant(member, members::CONSTRUCTOR, &skip())
}

fn arity(constructor: &SyntaxNode) -> usize {
    first_descendant(constructor, "formalParameters", &skip()).map_or(0, |formals| {
        all_descendants(formals)
            .into_iter()
            .filter(|n| n.kind == "formalParameter")
            .count()
    })
}

fn is_empty_member(member: &SyntaxNode) -> bool {
    member.kind == SEMICOLON
        || (member.kind == members::MEMBER
            && member.children.len() == 1
            && member.children[0].kind == SEMICOLON)
}

/// A constructor that is apart from the others, or out of parameter-count order.
pub fn constructors_declaration_grouping(by_arity: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| {
            matches!(k, "classBody" | "recordBody" | "enumBodyDeclarations")
        }) {
            let (mut seen, mut separated, mut previous) = (false, false, None::<usize>);
            for member in body
                .node
                .children
                .iter()
                .filter(|m| !is_empty_member(m) && m.kind != COMMENT_KIND)
            {
                let Some(constructor) = constructor_of(member) else {
                    separated |= seen;
                    continue;
                };
                let count = arity(constructor);
                if separated || (by_arity && previous.is_some_and(|p| count < p)) {
                    hits.push(Hit::at(member.span));
                }
                previous = Some(count);
                seen = true;
            }
        }
        hits
    })
}

fn superclass_name(class: &SyntaxNode) -> Option<String> {
    let written = text(class.child("typeType")?);
    Some(simple_name(written.split('<').next().unwrap_or(&written)).to_owned())
}

/// The classes of the file that a `new` expression with a class body extends, each name read where
/// it is written.
fn anonymously_extended(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let has_body = |node: &SyntaxNode| node.child("classCreatorRest").is_some_and(|rest| rest.child("classBody").is_some());
    let classes = LocalClasses::of(root);
    visits(root, &|k| k == "creator" || k == "innerCreator")
        .into_iter()
        .filter(|visit| has_body(visit.node))
        .filter_map(|visit| {
            let created = visit.node.child("createdName").or_else(|| visit.node.child("identifier"))?;
            classes.resolve(&visit.ancestors, &text(created))
        })
        .collect()
}

/// A class with only private constructors that is not final, abstract or extended in the file.
pub fn final_class() -> FindBoxed {
    Box::new(|root, _| {
        let all = types(root);
        let anonymous = anonymously_extended(root);
        let extended: BTreeSet<String> = all
            .iter()
            .filter(|v| v.node.kind == "classDeclaration")
            .filter_map(|v| superclass_name(v.node))
            .collect();
        all.iter()
            .filter(|v| v.node.kind == "classDeclaration")
            .filter(|v| {
                let words = type_modifiers(v);
                !words.iter().any(|w| w == "final" || w == "abstract")
                    && !extended.contains(&name(v.node))
                    && !anonymous.iter().any(|class| std::ptr::eq(*class, v.node))
            })
            .filter(|v| {
                let constructors: Vec<_> = members_of(v.node)
                    .into_iter()
                    .filter(|m| m.node.kind == members::CONSTRUCTOR)
                    .collect();
                !constructors.is_empty()
                    && constructors.iter().all(|c| {
                        crate::domain::checks::jnodes::holder_modifiers(c.holder)
                            .iter()
                            .any(|m| m == "private")
                    })
            })
            .map(|v| Hit::with(v.node.span, name(v.node)))
            .collect()
    })
}

fn class_of(wrapper: &SyntaxNode) -> Option<&SyntaxNode> {
    for child in &wrapper.children {
        if child.kind == "classDeclaration" {
            return Some(child);
        }
        if child.kind == "memberDeclaration" {
            return child.child("classDeclaration");
        }
    }
    None
}

fn child_says(node: &SyntaxNode, word: &str) -> bool {
    node.children.iter().any(|c| text(c) == word)
}

/// An abstract class without a supertype that declares no abstract method.
pub fn abstract_class_without_abstract_method() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "typeDeclaration" || k == members::MEMBER)
            .into_iter()
            .map(|v| v.node)
            .filter(|w| child_says(w, "abstract"))
            .filter_map(class_of)
            .filter(|class| !(child_says(class, "extends") || child_says(class, "implements")))
            .filter(|class| {
                !class.child("classBody").is_some_and(|body| {
                    kids(body, members::MEMBER)
                        .into_iter()
                        .any(|m| child_says(m, "abstract"))
                })
            })
            .map(|class| Hit::at(class.span))
            .collect()
    })
}

fn names_declared(field: &SyntaxNode) -> Vec<String> {
    all_descendants(field)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId" || n.kind == "constantDeclarator")
        .flat_map(|n| n.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect()
}

/// A non-final field of an exception class.
pub fn mutable_exception(format: JavaRegex, extended: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in types(root)
            .into_iter()
            .filter(|v| v.node.kind == "classDeclaration")
        {
            let exception = format.is_match(&name(visit.node))
                && superclass_name(visit.node).is_some_and(|s| extended.is_match(&s));
            if !exception {
                continue;
            }
            for member in members_of(visit.node)
                .into_iter()
                .filter(|m| m.node.kind == members::FIELD)
            {
                if !crate::domain::checks::jnodes::holder_modifiers(member.holder)
                    .iter()
                    .any(|m| m == "final")
                {
                    hits.extend(
                        names_declared(member.node)
                            .into_iter()
                            .map(|n| Hit::with(member.node.span, n)),
                    );
                }
            }
        }
        hits
    })
}
