//! Navigation helpers over Java declarations that several checks share.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, leaf_text, leaves, text, visits};

const MODIFIER_KINDS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "annotation"];

/// The first child of `kind`.
pub fn kid<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

/// The children of `kind`.
pub fn kids<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

/// The text of the identifier child, empty when there is none.
pub fn name(node: &SyntaxNode) -> String {
    kid(node, "identifier").map(text).unwrap_or_default()
}

/// A member of a class: the `classBodyDeclaration` holding the modifiers, and the declaration.
pub struct Member<'a> {
    /// The node that holds modifiers and annotations.
    pub holder: &'a SyntaxNode,
    /// The declaration itself.
    pub node: &'a SyntaxNode,
}

/// The members of a type's class body.
pub fn members_of(type_node: &SyntaxNode) -> Vec<Member<'_>> {
    let Some(body) = kid(type_node, members::CLASS_BODY) else {
        return Vec::new();
    };
    kids(body, members::MEMBER)
        .into_iter()
        .filter_map(|holder| {
            let node = members::declaration(holder)?;
            Some(Member { holder, node })
        })
        .collect()
}

/// The modifier and annotation texts of the declaration a visit stands for.
pub fn modifiers(visit: &Visit<'_>) -> Vec<String> {
    let up = &visit.ancestors;
    let Some(parent) = up.last() else {
        return Vec::new();
    };
    let holder = if parent.kind == "memberDeclaration" && up.len() > 1 {
        up[up.len() - 2]
    } else {
        parent
    };
    holder
        .children
        .iter()
        .filter(|c| MODIFIER_KINDS.contains(&c.kind.as_str()))
        .map(text)
        .collect()
}

/// The text of a type, without its annotations.
pub fn type_text(node: &SyntaxNode) -> String {
    if node.kind == "annotation" {
        return String::new();
    }
    if node.children.is_empty() {
        return leaf_text(node).to_owned();
    }
    node.children.iter().map(type_text).collect()
}

/// The written types of a method's parameters, `...` appended for a variable arity one.
pub fn parameter_types(method: &SyntaxNode) -> Vec<String> {
    let Some(list) = kid(method, "formalParameters") else {
        return Vec::new();
    };
    visits(list, &|k| k == "formalParameter")
        .into_iter()
        .filter_map(|visit| {
            let ty = kid(visit.node, "typeType")?;
            let varargs = visit.node.children.iter().any(|c| c.kind == "'...'");
            Some(format!(
                "{}{}",
                type_text(ty),
                if varargs { "..." } else { "" }
            ))
        })
        .collect()
}

/// Whether a written type is `Object`.
pub fn is_object(written: &str) -> bool {
    written == "Object" || written == "java.lang.Object"
}

/// The methods declared in the body of a type, enum constants' bodies not included.
pub fn methods_of(type_node: &SyntaxNode) -> Vec<&SyntaxNode> {
    const CONTAINERS: [&str; 4] = [
        "classBody",
        "classBodyDeclaration",
        "memberDeclaration",
        "enumBodyDeclarations",
    ];
    let mut found = Vec::new();
    let mut pending = vec![type_node];
    while let Some(node) = pending.pop() {
        for child in node.children.iter().rev() {
            if child.kind == members::METHOD {
                found.push(child);
            } else if CONTAINERS.contains(&child.kind.as_str()) {
                pending.push(child);
            }
        }
    }
    found.sort_by_key(|m| m.span.start_offset());
    found
}

/// The names a field declaration declares.
pub fn field_names(field: &SyntaxNode) -> Vec<String> {
    all_descendants(field)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .flat_map(|id| id.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect()
}

/// The part of a qualified name after its last dot.
pub fn simple_name(qualified: &str) -> &str {
    qualified.rsplit('.').next().unwrap_or(qualified)
}

fn field_declarations(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    kids(body, members::MEMBER)
        .into_iter()
        .flat_map(|member| kids(member, "memberDeclaration"))
        .flat_map(|holder| kids(holder, members::FIELD))
        .collect()
}

/// The end of a field declared as an empty array.
static EMPTY_ARRAY: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new(
        "=(?:new[\\w.<>?]+(?:\\[])*\\[0](?:\\[])*|new[\\w.<>?]+\\[]\\{}|\\{})[,;]?$",
    )
});

/// The names of the fields of a class body that are declared as non-empty arrays.
pub fn array_names(body: &SyntaxNode) -> BTreeSet<String> {
    field_declarations(body)
        .into_iter()
        .filter(|field| {
            let written = text(field);
            written.contains("[]") && !EMPTY_ARRAY.is_match(&written)
        })
        .flat_map(field_names)
        .collect()
}

/// The annotation texts (starting with `@`) of a parameter or member holder.
pub fn annotation_texts(declaration: &SyntaxNode) -> Vec<String> {
    declaration
        .children
        .iter()
        .filter(|c| {
            matches!(
                c.kind.as_str(),
                "modifier" | "classOrInterfaceModifier" | "variableModifier"
            )
        })
        .map(text)
        .filter(|t| t.starts_with('@'))
        .collect()
}

/// The names imported by a file, `.*` appended to on-demand imports; static imports left out.
pub fn imported(root: &SyntaxNode) -> BTreeSet<String> {
    kids(root, "importDeclaration")
        .into_iter()
        .filter(|d| kid(d, "'static'").is_none())
        .filter_map(|d| {
            let written = text(kid(d, "qualifiedName")?);
            Some(if kid(d, "'*'").is_some() {
                format!("{written}.*")
            } else {
                written
            })
        })
        .collect()
}

/// Whether `simple` names `qualified` through the imports of the file.
pub fn resolves(imports: &BTreeSet<String>, simple: &str, qualified: &str) -> bool {
    let package = &qualified[..qualified.len().saturating_sub(simple.len() + 1)];
    imports.contains(qualified) || imports.contains(&format!("{package}.*"))
}

/// The leaves' text of a node, for matching whole constructs.
pub fn flat(node: &SyntaxNode) -> String {
    leaves(node)
        .into_iter()
        .map(|l| leaf_text(l).to_owned())
        .collect()
}

/// The simple name of an annotation written as text, such as `@a.B(1)` giving `B`.
pub fn annotation_simple_name(annotation: &str) -> &str {
    let bare = annotation.strip_prefix('@').unwrap_or(annotation);
    let bare = bare.split('(').next().unwrap_or(bare);
    simple_name(bare)
}

/// The modifier and annotation texts held by a member's `classBodyDeclaration`.
pub fn holder_modifiers(holder: &SyntaxNode) -> Vec<String> {
    holder
        .children
        .iter()
        .filter(|c| c.kind == "modifier" || c.kind == "classOrInterfaceModifier")
        .map(text)
        .collect()
}
