//! Java checks that compare declared or instantiated type names with a list.
use crate::domain::checks::jsyntax::annotations_of;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, leaves, text, visits};

const METHOD: &str = "methodDeclaration";

fn child_name(node: &SyntaxNode) -> String {
    node.children
        .iter()
        .find(|c| c.kind == "identifier")
        .map(text)
        .unwrap_or_default()
}

fn class_name(creator: &SyntaxNode) -> String {
    text(creator)
        .chars()
        .take_while(|c| !"(<[{".contains(*c))
        .collect()
}

/// `new` of one of `classes`.
pub fn illegal_instantiation(classes: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|visit| {
                let parts = &visit.node.children;
                if parts.len() < 2 || text(&parts[0]) != "new" {
                    return None;
                }
                let name = class_name(&parts[1]);
                classes
                    .contains(&name)
                    .then(|| Hit::with(parts[0].span, name))
            })
            .collect()
    })
}

fn raw_name(written: &str) -> String {
    let base = written.split('<').next().unwrap_or(written);
    base.split('[').next().unwrap_or(base).to_owned()
}

fn declared_type(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    if declaration.kind == METHOD {
        return declaration
            .children
            .iter()
            .find(|c| c.kind == "typeTypeOrVoid");
    }
    let skip: BTreeSet<String> = ["block", "classBody"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    first_descendant(declaration, "typeType", &skip)
}

/// Whether the simple name, where `ancestors` stand, means another class than the one of
/// `java.util`: one imported from another package, or else one declared around the use.
fn other_class(ancestors: &[&SyntaxNode], name: &str) -> bool {
    let Some(&root) = ancestors.first() else {
        return false;
    };
    let imports: Vec<String> = visits(root, &|k| k == "importDeclaration")
        .into_iter()
        .filter_map(|visit| visit.node.children.iter().find(|c| c.kind == "qualifiedName").map(text))
        .collect();
    let imported = imports.iter().filter_map(|path| path.rsplit_once('.')).find(|(_, last)| *last == name);
    if let Some((package, _)) = imported {
        return package != "java.util";
    }
    let declares = |node: &SyntaxNode| {
        matches!(node.kind.as_str(), "classDeclaration" | "interfaceDeclaration" | "enumDeclaration" | "recordDeclaration") && child_name(node) == name
    };
    // The types of the file and the member and local types of everything around the use.
    ancestors.iter().any(|scope| {
        declares(scope)
            || scope.children.iter().any(|child| {
                declares(child)
                    || child.children.iter().any(|inner| declares(inner) || inner.children.iter().any(declares))
            })
    })
}

/// A variable, parameter, field or method declared with one of the `illegal` types. With
/// `defaults` the names are those of `java.util`, so a file's own class of such a name is none.
pub fn illegal_type(illegal: BTreeSet<String>, defaults: bool) -> FindBoxed {
    const DECLARATIONS: [&str; 4] = [
        "localVariableDeclaration",
        "fieldDeclaration",
        "formalParameter",
        METHOD,
    ];
    Box::new(move |root, _| {
        visits(root, &|k| DECLARATIONS.contains(&k))
            .into_iter()
            .filter_map(|visit| {
                let ty = declared_type(visit.node)?;
                let name = raw_name(&text(ty));
                let first = leaves(ty).into_iter().next()?;
                (illegal.contains(&name) && !(defaults && other_class(&visit.ancestors, &name))).then(|| Hit::with(first.span, name))
            })
            .collect()
    })
}

/// How `illegal-throws` chooses what to skip.
pub struct IllegalThrows {
    /// Exception class names that may not be declared.
    pub classes: BTreeSet<String>,
    /// Method names that are never reported.
    pub ignored_names: BTreeSet<String>,
    /// Whether methods annotated `@Override` are skipped.
    pub ignore_overridden: bool,
}

fn overrides(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rev()
        .find(|a| a.kind == "classBodyDeclaration")
        .is_some_and(|member| {
            let marked = annotations_of(member);
            marked.contains("Override") || marked.contains("java.lang.Override")
        })
}

/// A `throws` clause that names one of the illegal classes.
pub fn illegal_throws(config: IllegalThrows) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == METHOD) {
            let skipped = config.ignored_names.contains(&child_name(visit.node))
                || (config.ignore_overridden && overrides(&visit.ancestors));
            if skipped {
                continue;
            }
            for list in visit
                .node
                .children
                .iter()
                .filter(|c| c.kind == "qualifiedNameList")
            {
                hits.extend(
                    list.children
                        .iter()
                        .filter(|c| c.kind == "qualifiedName" && config.classes.contains(&text(c)))
                        .map(|c| Hit::with(c.span, text(c))),
                );
            }
        }
        hits
    })
}

fn returns(method: &SyntaxNode) -> usize {
    visits(method, &|k| k == "statement")
        .into_iter()
        .filter(|v| v.node.children.iter().any(|c| c.kind == "'return'"))
        .filter(|v| {
            !v.ancestors.iter().any(|a| {
                matches!(
                    a.kind.as_str(),
                    "lambdaExpression" | "classBody" | "interfaceBody"
                )
            })
        })
        .count()
}

fn is_void(method: &SyntaxNode) -> bool {
    method
        .children
        .iter()
        .any(|c| c.kind == "typeTypeOrVoid" && text(c) == "void")
}

/// A method with more `return` statements than `max`, or `max_void` when it returns nothing.
pub fn return_count(max: usize, max_void: usize) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == METHOD)
            .into_iter()
            .filter_map(|visit| {
                let count = returns(visit.node);
                let limit = if is_void(visit.node) { max_void } else { max };
                (count > limit)
                    .then(|| Hit::with_limit(visit.node.span, count.to_string(), limit.to_string()))
            })
            .collect()
    })
}
