//! More Java checks that read only the shape of the tree.
use super::members;
use super::support::{Find, FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

fn only<'a>(kind: &str, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
    visits(root, &|k| k == kind)
        .into_iter()
        .map(|visit| visit.node)
        .collect()
}

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

/// `System.exit` or `Runtime.halt` outside a `main` method.
pub fn terminate_vm() -> FindBoxed {
    let terminate =
        pattern("^(?:(?:java\\.lang\\.)?System|Runtime\\.getRuntime\\(\\))\\.(?:exit|halt)\\(");
    Box::new(move |root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| terminate.is_match(&text(visit.node)) && !in_main(&visit.ancestors))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn in_main(up: &[&SyntaxNode]) -> bool {
    up.iter()
        .rev()
        .find(|node| node.kind == "methodDeclaration")
        .is_some_and(|method| {
            method
                .children
                .iter()
                .any(|c| c.kind == "identifier" && text(c) == "main")
        })
}

/// An anonymous class body longer than `max` lines.
pub fn anonymous_lines(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        only("classCreatorRest", root)
            .into_iter()
            .flat_map(|creation| creation.children.iter())
            .filter(|child| child.kind == "classBody")
            .filter_map(|body| {
                let lines = body.span.end_line() - body.span.start_line() + 1;
                (lines > max).then(|| Hit::with(body.span, lines.to_string()))
            })
            .collect()
    })
}

/// An array initializer closed on its own line without a trailing comma.
pub fn array_trailing_comma(always_demand: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for initializer in only("arrayInitializer", root) {
            let children = &initializer.children;
            if children.len() < 3 {
                continue;
            }
            let close = &children[children.len() - 1];
            let last = &children[children.len() - 2];
            if close.kind != "'}'" || last.kind == "','" || last.kind == "'{'" {
                continue;
            }
            if always_demand || close.span.start_line() > last.span.end_line() {
                hits.push(Hit::at(close.span));
            }
        }
        hits
    })
}

/// A `catch` of one of `illegal` exception classes.
pub fn illegal_catch(illegal: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for clause in only("catchClause", root) {
            for catch_type in clause.children.iter().filter(|c| c.kind == "catchType") {
                for name in catch_type
                    .children
                    .iter()
                    .filter(|c| c.kind == "qualifiedName")
                {
                    let written = text(name);
                    if illegal.contains(&written) {
                        hits.push(Hit::with(clause.span, written));
                    }
                }
            }
        }
        hits
    })
}

fn interface_members(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    body.children
        .iter()
        .filter(|d| d.kind == "interfaceBodyDeclaration")
        .flat_map(|d| d.children.iter())
        .filter(|c| c.kind == "interfaceMemberDeclaration")
        .flat_map(|m| m.children.iter())
        .collect()
}

/// A constant declared in an interface that declares no method.
pub const CONSTANTS_IN_INTERFACE: Find = |root, _| {
    let mut hits = Vec::new();
    for body in only("interfaceBody", root) {
        let declared = interface_members(body);
        let has_method = declared.iter().any(|m| {
            m.kind == "interfaceMethodDeclaration" || m.kind == "genericInterfaceMethodDeclaration"
        });
        if !has_method {
            hits.extend(
                declared
                    .into_iter()
                    .filter(|m| m.kind == "constDeclaration")
                    .map(|m| Hit::at(m.span)),
            );
        }
    }
    hits
};

fn field_members(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    members::body(class)
        .map(members::members)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| members::declaration(m).is_some_and(|d| d.kind == members::FIELD))
        .collect()
}

fn field_names(field: &SyntaxNode) -> Vec<String> {
    all_descendants(field)
        .into_iter()
        .filter(|node| node.kind == "variableDeclaratorId")
        .flat_map(|id| id.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect()
}

fn modifier_words(node: &SyntaxNode) -> Vec<String> {
    node.children
        .iter()
        .filter(|c| c.kind == "modifier" || c.kind == "classOrInterfaceModifier")
        .map(text)
        .collect()
}

/// `target = null` where the target is not a final field of an enclosing class.
pub fn null_assignment() -> FindBoxed {
    let assignment = pattern("^([\\w.\\[\\]]+)=null$");
    Box::new(move |root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| {
                assignment.captures(&text(visit.node)).is_some_and(|found| {
                    let target = found.text(1);
                    let name = target.rsplit('.').next().unwrap_or(target);
                    !visit
                        .ancestors
                        .iter()
                        .filter(|n| n.kind == "classDeclaration")
                        .any(|class| declares_final(class, name))
                })
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn declares_final(class: &SyntaxNode, name: &str) -> bool {
    field_members(class).into_iter().any(|field| {
        modifier_words(field).iter().any(|m| m == "final")
            && field_names(members::declaration_of(field))
                .iter()
                .any(|n| n == name)
    })
}

/// A class that is not serializable but declares a `transient` field.
pub const TRANSIENT_IN_PLAIN_CLASS: Find = |root, _| {
    only("classDeclaration", root)
        .into_iter()
        .filter(|class| {
            let header: Vec<String> = class
                .children
                .iter()
                .filter(|c| c.kind != "classBody")
                .map(|c| format!("{}:{}", c.kind, text(c)))
                .collect();
            let header = header.join(" ");
            !header.contains("'extends'")
                && !header.contains("Serializable")
                && !header.contains("Externalizable")
                && field_members(class)
                    .into_iter()
                    .any(|m| modifier_words(m).iter().any(|w| w == "transient"))
        })
        .map(|class| Hit::at(class.span))
        .collect()
};
