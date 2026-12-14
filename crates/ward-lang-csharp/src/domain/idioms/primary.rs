//! `primary-constructor-preferred`: a class or struct with one constructor that does nothing but
//! copy its parameters into the fields and properties the type declares (`x = p;` or
//! `this.x = p;`), and that calls no other constructor of the type. The parameters of a primary
//! constructor say the same with less code. The constructor is reported.

use super::{is_tokens, statements_of};
use crate::domain::syntax::tokens;
use crate::domain::modern::statement;
use crate::domain::syntax::{child, children, is_assignment, name_text, sole_descendant, text};
use crate::domain::typed::{TypeDecl, type_declarations};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

#[must_use]
pub fn primary_constructor_preferred(root: &SyntaxNode) -> Vec<Span> {
    type_declarations(root)
        .iter()
        .filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && !d.mods.contains("partial"))
        .filter_map(copying_constructor)
        .collect()
}

/// The name of the type's only constructor when it only copies its parameters.
fn copying_constructor(decl: &TypeDecl<'_>) -> Option<Span> {
    let mut constructors = decl.members.iter().filter(|m| m.body.kind == "constructor_declaration");
    let only = constructors.next().filter(|_| constructors.next().is_none())?;
    if only.attributed || only.mods.contains("static") || child(decl.node, "parameter_list").is_some() {
        return None;
    }
    let constructor = only.body;
    let parameters: Vec<String> = child(constructor, "parameter_list").into_iter().flat_map(|l| children(l, "parameter")).filter_map(|p| child(p, "identifier")).map(text).collect();
    let chained = child(constructor, "constructor_initializer").is_some_and(|i| tokens(i).get(1).is_none_or(|t| t != "base"));
    let body = child(constructor, "method_body").and_then(|b| child(b, "block"))?;
    let copies = statements_of(body);
    let declared = declared_names(decl);
    let all_copy = !copies.is_empty() && copies.iter().all(|s| copies_parameter(s, &parameters, &declared));
    (!parameters.is_empty() && !chained && all_copy).then(|| child(constructor, "identifier").map_or(constructor.span, |n| n.span))
}

fn declared_names(decl: &TypeDecl<'_>) -> Vec<String> {
    let mut names = Vec::new();
    for member in &decl.members {
        match member.body.kind.as_str() {
            "property_declaration" => names.extend(child(member.body, "member_name").map(name_text)),
            "field_declaration" => {
                let declarators = child(member.body, "variable_declarators").into_iter().flat_map(|l| children(l, "variable_declarator"));
                names.extend(declarators.filter_map(|d| child(d, "identifier")).map(text));
            }
            _ => {}
        }
    }
    names
}

/// `member = parameter;` or `this.member = parameter;`.
fn copies_parameter(node: &SyntaxNode, parameters: &[String], declared: &[String]) -> bool {
    let node = statement(node);
    let Some(assignment) = child(node, "statement_expression").and_then(|e| sole_descendant(e, "expression")).filter(|e| is_assignment(e)) else { return false };
    let target = tokens(&assignment.children[0]);
    let member = match target.as_slice() {
        [name] => name,
        [this, dot, name] if this == "this" && dot == "." => name,
        _ => return false,
    };
    let value = tokens(&assignment.children[2]);
    is_tokens(&assignment.children[1], &["="]) && declared.contains(member) && matches!(value.as_slice(), [p] if parameters.contains(p))
}
