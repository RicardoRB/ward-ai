//! The two rules on a local variable that holds a tuple whose element names are written next to
//! the variable, either in its type (`(string name, int age) c = ...`) or in a tuple literal it is
//! initialised with (`var c = (name: "a", age: 3);`). A tuple that comes out of a call is not
//! decided here: its element names are not in the facts.
//!
//! - `explicit-tuple-name`: `c.Item1` where the first element has a name; write `c.name`.
//! - `deconstructed-variable-declaration`: a tuple whose every element is named and whose variable
//!   is used only to read its elements by name; declare the elements as variables instead.
//!
//! The uses are read in the statements after the declaration in the same block. A tuple with an
//! element called `ItemN`, or a name that something else in the member also uses, is left alone.

use crate::domain::modern::{single_variable, statement};
use crate::domain::syntax::{child, children, name_text, sole_descendant, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("explicit-tuple-name", explicit_name),
    ("deconstructed-variable-declaration", deconstructed),
];

/// A local tuple: its name, the written element names, the declaration and the statements after it.
struct Local<'a> {
    name: String,
    names: Vec<Option<String>>,
    declaration: &'a SyntaxNode,
    scope: Vec<&'a SyntaxNode>,
    body: &'a SyntaxNode,
}

pub(crate) fn explicit_name(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for local in locals(root).iter().filter(|l| !l.names.iter().flatten().any(|n| n.starts_with("Item"))) {
        for (access, member) in accesses(local) {
            let at = member.strip_prefix("Item").and_then(|n| n.parse::<usize>().ok());
            if at.is_some_and(|n| local.names.get(n.wrapping_sub(1)).is_some_and(Option::is_some)) {
                found.push(access.span);
            }
        }
    }
    found
}

pub(crate) fn deconstructed(root: &SyntaxNode) -> Vec<Span> {
    locals(root).iter().filter(|l| only_read_by_name(l)).map(|l| l.declaration.span).collect()
}

fn only_read_by_name(local: &Local<'_>) -> bool {
    let names: Vec<&str> = local.names.iter().flatten().map(String::as_str).collect();
    let used = accesses(local);
    let all_named = names.len() == local.names.len() && names.len() > 1 && names.iter().enumerate().all(|(i, n)| !names[..i].contains(n));
    all_named
        && !used.is_empty()
        && used.iter().all(|(_, member)| names.contains(&member.as_str()))
        && local.scope.iter().map(|s| count(s, &local.name)).sum::<usize>() == used.len()
        && names.iter().all(|n| count(local.body, n) == 1 + used.iter().filter(|(_, member)| member == n).count())
}

/// The `name.member` reads of the local in its scope, unless the name is declared again there.
fn accesses<'a>(local: &Local<'a>) -> Vec<(&'a SyntaxNode, String)> {
    if local.scope.iter().any(|s| redeclares(s, &local.name)) {
        return Vec::new();
    }
    let mut found = Vec::new();
    local.scope.iter().for_each(|s| member_reads(s, &local.name, &mut found));
    found
}

fn member_reads<'a>(node: &'a SyntaxNode, variable: &str, found: &mut Vec<(&'a SyntaxNode, String)>) {
    if let (true, [owner, dot, member]) = (node.kind == "primary_expression", node.children.as_slice())
        && text(owner) == variable
        && text(dot) == "."
        && member.kind == "identifier"
    {
        found.push((node, text(member)));
    }
    node.children.iter().for_each(|c| member_reads(c, variable, found));
}

fn count(node: &SyntaxNode, name: &str) -> usize {
    usize::from(node.kind == "identifier" && text(node) == name) + node.children.iter().map(|c| count(c, name)).sum::<usize>()
}

fn redeclares(node: &SyntaxNode, name: &str) -> bool {
    let declares = matches!(node.kind.as_str(), "local_variable_declarator" | "foreach_statement") || node.kind.ends_with("parameter");
    (declares && name_text(node) == name) || node.children.iter().any(|c| redeclares(c, name))
}

fn locals(root: &SyntaxNode) -> Vec<Local<'_>> {
    let mut found = Vec::new();
    collect(root, root, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, body: &'a SyntaxNode, found: &mut Vec<Local<'a>>) {
    let body = if node.kind == "member_body" { node } else { body };
    if node.kind == "statement_list" {
        for (at, first) in node.children.iter().map(statement).enumerate() {
            if let Some((name, names, declaration)) = tuple_declaration(first) {
                let scope = node.children[at + 1..].iter().collect();
                found.push(Local { name, names, declaration, scope, body });
            }
        }
    }
    node.children.iter().for_each(|c| collect(c, body, found));
}

/// The variable, the written element names and the statement of `T x = ...;` that declares a tuple.
fn tuple_declaration(statement: &SyntaxNode) -> Option<(String, Vec<Option<String>>, &SyntaxNode)> {
    let (name, declarator) = single_variable(statement)?;
    let declaration = child(statement, "local_variable_declaration")?;
    let written = child(declaration, "local_variable_type")?;
    let names = match child(written, "type_") {
        Some(ty) => children(sole_descendant(ty, "tuple_type")?, "tuple_type_element").map(|e| child(e, "identifier").map(text)).collect(),
        None if text(written) == "var" => literal_names(child(declarator, "local_variable_initializer")?)?,
        None => return None,
    };
    Some((name, names, statement))
}

fn literal_names(initializer: &SyntaxNode) -> Option<Vec<Option<String>>> {
    let tuple = sole_descendant(initializer, "tuple_expression")?;
    Some(children(tuple, "tuple_element").map(|e| e.children.first().filter(|c| c.kind == "identifier" && e.children.get(1).is_some_and(|x| text(x) == ":")).map(text)).collect())
}
