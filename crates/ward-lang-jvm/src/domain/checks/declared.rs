//! Java checks on what a declaration says about itself: annotations, throws, names, qualifiers.
use crate::domain::tree_shapes::MEMBER_ACCESS_PARTS;
use super::jnodes::{annotation_simple_name, annotation_texts, kid, kids, members_of, name};
use super::jsyntax::{assignment_target, assignments, type_modifiers, types};
use super::members;
use super::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The children of `if (condition) body`.
const IF_STATEMENT_PARTS: usize = 5;

const HOLDERS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "variableModifier"];

fn holder_children(parameter: &SyntaxNode) -> Vec<&SyntaxNode> {
    parameter
        .children
        .iter()
        .filter(|c| HOLDERS.contains(&c.kind.as_str()))
        .collect()
}

fn has_annotation(node: &SyntaxNode) -> bool {
    node.kind == "annotation" || node.children.iter().any(has_annotation)
}

fn is_constant(parameter: &SyntaxNode) -> bool {
    let holders = holder_children(parameter);
    let annotated = holders.iter().any(|holder| {
        super::finder_checks::all_descendants(holder)
            .into_iter()
            .chain(std::iter::once(*holder))
            .filter(|n| n.kind == "annotation")
            .any(|a| annotation_simple_name(&text(a)) == "CompileTimeConstant")
    });
    let is_final = holders
        .iter()
        .filter(|h| !has_annotation(h))
        .any(|h| text(h) == "final");
    annotated && !is_final
}

fn reassigned(parameter: &SyntaxNode, up: &[&SyntaxNode]) -> bool {
    let written = kid(parameter, "variableDeclaratorId")
        .map(text)
        .unwrap_or_default();
    if written.is_empty() {
        return false;
    }
    up.iter()
        .rev()
        .find(|a| a.kind == members::METHOD || a.kind == members::CONSTRUCTOR)
        .is_some_and(|callable| {
            assignments(callable)
                .into_iter()
                .any(|a| assignment_target(a) == written)
        })
}

/// A `@CompileTimeConstant` parameter that is neither `final` nor left unassigned.
pub fn non_final_compile_time_constant() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "formalParameter")
            .into_iter()
            .filter(|v| is_constant(v.node) && reassigned(v.node, &v.ancestors))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn is_empty_body(body: &SyntaxNode) -> bool {
    let [only] = body.children.as_slice() else {
        return false;
    };
    only.kind == "';'"
        || (only.kind == "block" && !only.children.iter().any(|c| c.kind == "blockStatement"))
}

/// An `if` without `else` whose body is empty.
pub fn empty_if() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "statement")
            .into_iter()
            .map(|v| v.node)
            .filter(|s| {
                s.children.len() == IF_STATEMENT_PARTS
                    && s.children[0].kind == "'if'"
                    && is_empty_body(&s.children[4])
            })
            .map(|s| Hit::at(s.span))
            .collect()
    })
}

/// A non-final, non-volatile field without `@GuardedBy` in a `@ThreadSafe` class.
pub fn thread_safe_fields() -> FindBoxed {
    const TYPES: [&str; 3] = ["classDeclaration", "enumDeclaration", "recordDeclaration"];
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| TYPES.contains(&k)) {
            let safe = visit.ancestors.last().is_some_and(|parent| {
                annotation_texts(parent)
                    .iter()
                    .any(|a| annotation_simple_name(a) == "ThreadSafe")
            });
            if !safe {
                continue;
            }
            hits.extend(
                members_of(visit.node)
                    .into_iter()
                    .filter(|m| m.node.kind == members::FIELD)
                    .filter(|m| {
                        let words: Vec<String> = m
                            .holder
                            .children
                            .iter()
                            .filter(|c| {
                                c.kind == "modifier" || c.kind == "classOrInterfaceModifier"
                            })
                            .map(text)
                            .collect();
                        !words.iter().any(|w| w == "final" || w == "volatile")
                            && !annotation_texts(m.holder)
                                .iter()
                                .any(|a| annotation_simple_name(a) == "GuardedBy")
                    })
                    .map(|m| Hit::at(m.holder.span)),
            );
        }
        hits
    })
}

fn body_declarations(type_node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(body) = type_node
        .children
        .iter()
        .find(|c| c.kind == "classBody" || c.kind == "interfaceBody")
    else {
        return Vec::new();
    };
    body.children
        .iter()
        .filter(|w| w.kind == "classBodyDeclaration" || w.kind == "interfaceBodyDeclaration")
        .flat_map(|w| w.children.iter())
        .filter(|h| h.kind == "memberDeclaration" || h.kind == "interfaceMemberDeclaration")
        .flat_map(|h| h.children.iter())
        .map(|d| {
            if d.kind.starts_with("generic") {
                d.children.last().unwrap_or(d)
            } else {
                d
            }
        })
        .collect()
}

/// An interface that declares constants and no method, or nothing at all unless markers are allowed.
pub fn interface_is_type(allow_marker: bool) -> FindBoxed {
    Box::new(move |root, _| {
        types(root)
            .into_iter()
            .filter(|v| v.node.kind == "interfaceDeclaration")
            .filter(|v| {
                let declared = body_declarations(v.node);
                let method = declared
                    .iter()
                    .any(|d| d.kind.ends_with("MethodDeclaration"));
                let field = declared.iter().any(|d| d.kind == "constDeclaration");
                !method && (field || (!allow_marker && declared.is_empty()))
            })
            .map(|v| Hit::with(v.node.span, name(v.node)))
            .collect()
    })
}

/// A method that lists more than `max` exceptions in its `throws` clause.
pub fn throws_count(max: usize, ignore_private: bool) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| {
            k == members::METHOD || k == "interfaceMethodDeclaration"
        })
        .into_iter()
        .filter_map(|visit| {
            let count: usize = kids(visit.node, "qualifiedNameList")
                .into_iter()
                .map(|list| kids(list, "qualifiedName").len())
                .sum();
            let private = ignore_private && type_modifiers(&visit).iter().any(|m| m == "private");
            (count > max && !private).then(|| Hit::with(visit.node.span, count.to_string()))
        })
        .collect()
    })
}

fn qualifier(expression: &SyntaxNode) -> Option<String> {
    let parts = &expression.children;
    (parts.len() == MEMBER_ACCESS_PARTS && parts[2].kind == "'this'" && parts[0].kind == "expression")
        .then(|| text(&parts[0]))
}

fn enclosing(up: &[&SyntaxNode]) -> String {
    const KINDS: [&str; 4] = [
        "classDeclaration",
        "interfaceDeclaration",
        "enumDeclaration",
        "recordDeclaration",
    ];
    for ancestor in up.iter().rev() {
        if ancestor.kind == "classCreatorRest" {
            return String::new();
        }
        if KINDS.contains(&ancestor.kind.as_str()) {
            return name(ancestor);
        }
    }
    String::new()
}

/// `Outer.this` written inside `Outer` itself.
pub fn useless_qualified_this() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|visit| {
                let written = qualifier(visit.node).filter(|q| !q.is_empty())?;
                (written == enclosing(&visit.ancestors))
                    .then(|| Hit::with(visit.node.span, written))
            })
            .collect()
    })
}

/// A top-level type that is not named after its source file.
pub fn type_name_mismatch() -> FindBoxed {
    const TYPES: [&str; 4] = [
        "classDeclaration",
        "interfaceDeclaration",
        "enumDeclaration",
        "recordDeclaration",
    ];
    Box::new(|root, unit| {
        let file = unit.path().rsplit('/').next().unwrap_or("");
        let base = file.strip_suffix(".java").unwrap_or(file);
        if base.is_empty() {
            return Vec::new();
        }
        let declared: Vec<_> = kids(root, "typeDeclaration")
            .into_iter()
            .flat_map(|declaration| {
                declaration
                    .children
                    .iter()
                    .filter(|c| TYPES.contains(&c.kind.as_str()))
                    .map(move |c| (declaration, name(c)))
            })
            .collect();
        // The type that carries the file name is the main one; its helper types may be named as they like.
        if declared.iter().any(|(_, found)| found == base) {
            return Vec::new();
        }
        declared
            .into_iter()
            .map(|(declaration, found)| Hit::with(declaration.span, found))
            .collect()
    })
}
