//! Checks of imports, enum cases, loops and generic parameters.
use super::trees::{child, children, compact, descendants, has_token};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// Submodules that importing their module does not bring in, so both imports are needed. Syntax
/// cannot tell such a submodule from another one.
const EXPLICIT_SUBMODULES: &[&str] = &["CoreImage.CIFilterBuiltins", "UIKit.UIGestureRecognizerSubclass"];

/// `swift-duplicate-imports`: an import repeated outside `#if`, or a submodule of another import
/// that has no attributes.
#[must_use]
pub fn duplicate_imports(root: &SyntaxNode) -> Vec<Span> {
    let mut imports = Vec::new();
    collect_imports(root, false, &mut imports);
    let paths: Vec<String> = imports.iter().map(|(node, _)| import_path(node)).collect();
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for (index, (node, conditional)) in imports.iter().enumerate() {
        let path = &paths[index];
        let repeated = !conditional && !seen.insert(path.clone());
        let submodule = !compact(node).starts_with('@')
            && !EXPLICIT_SUBMODULES.contains(&path.as_str())
            && paths.iter().enumerate().any(|(other, text)| {
                other != index && text != path && path.starts_with(&format!("{text}."))
            });
        if repeated || submodule {
            found.push(node.span);
        }
    }
    found
}

fn collect_imports<'a>(node: &'a SyntaxNode, inside: bool, out: &mut Vec<(&'a SyntaxNode, bool)>) {
    let nested = inside || node.kind == "conditional_compilation_block";
    if node.kind == "import_declaration" {
        out.push((node, nested));
    }
    node.children
        .iter()
        .for_each(|child| collect_imports(child, nested, out));
}

fn import_path(node: &SyntaxNode) -> String {
    child(node, "import_path").map(compact).unwrap_or_default()
}

/// `swift-duplicate-enum-cases`: every case name of an enum that appears more than once.
#[must_use]
pub fn duplicate_enum_cases(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for enumeration in descendants(root, "enum_declaration") {
        let mut names = Vec::new();
        if let Some(members) = child(enumeration, "union_style_enum")
            .and_then(|u| child(u, "union_style_enum_members"))
        {
            enum_members(members, &mut names);
        }
        let mut by_name: Vec<(String, Vec<Span>)> = Vec::new();
        for name in names {
            let text = compact(name);
            match by_name.iter_mut().find(|(key, _)| *key == text) {
                Some((_, spans)) => spans.push(name.span),
                None => by_name.push((text, vec![name.span])),
            }
        }
        found.extend(
            by_name
                .into_iter()
                .filter(|(_, spans)| spans.len() > 1)
                .flat_map(|(_, s)| s),
        );
    }
    found
}

fn enum_members<'a>(members: &'a SyntaxNode, names: &mut Vec<&'a SyntaxNode>) {
    for node in &members.children {
        match node.kind.as_str() {
            "union_style_enum_member" => {
                if let Some(list) = child(node, "union_style_enum_case_clause")
                    .and_then(|clause| child(clause, "union_style_enum_case_list"))
                {
                    enum_cases(list, names);
                }
            }
            "union_style_enum_members" => enum_members(node, names),
            _ => {}
        }
    }
}

fn enum_cases<'a>(list: &'a SyntaxNode, names: &mut Vec<&'a SyntaxNode>) {
    for node in &list.children {
        match node.kind.as_str() {
            "union_style_enum_case" => names.extend(child(node, "enum_case_name")),
            "union_style_enum_case_list" => enum_cases(node, names),
            _ => {}
        }
    }
}

/// `swift-for-where`: a `for` loop whose whole body is one `if` with one simple condition and no
/// `else`.
#[must_use]
pub fn for_where(root: &SyntaxNode) -> Vec<Span> {
    descendants(root, "for_in_statement")
        .into_iter()
        .filter_map(only_if)
        .filter(|branch| child(branch, "else_clause").is_none() && single_simple_condition(branch))
        .map(|branch| branch.span)
        .collect()
}

fn only_if(loop_node: &SyntaxNode) -> Option<&SyntaxNode> {
    if child(loop_node, "where_clause").is_some() {
        return None;
    }
    let mut statements = Vec::new();
    statement_list(child(loop_node, "code_block")?, &mut statements);
    match statements.as_slice() {
        [only] => child(only, "branch_statement").and_then(|branch| child(branch, "if_statement")),
        _ => None,
    }
}

fn statement_list<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for node in &node.children {
        if node.kind == "statement" {
            out.push(node);
        } else if matches!(node.kind.as_str(), "statements" | "statements_impl") {
            statement_list(node, out);
        }
    }
}

fn single_simple_condition(branch: &SyntaxNode) -> bool {
    let conditions: Vec<&SyntaxNode> = child(branch, "condition_list")
        .map(|list| children(list, "condition").collect())
        .unwrap_or_default();
    let [condition] = conditions.as_slice() else {
        return false;
    };
    let text = compact(condition);
    ["optional_binding_condition", "case_condition", "availability_condition"]
        .iter()
        .all(|kind| descendants(condition, kind).is_empty())
        && !text.contains("&&")
        && !text.contains("||")
}

/// `swift-generic-type-name`: a generic parameter whose name is not `[A-Z][A-Za-z0-9]{0,19}`.
#[must_use]
pub fn generic_type_name(root: &SyntaxNode) -> Vec<Span> {
    descendants(root, "generic_parameter")
        .into_iter()
        .filter(|parameter| !has_token(parameter, "let"))
        .filter_map(|parameter| {
            descendants(parameter, "declaration_identifier")
                .into_iter()
                .next()
        })
        .filter(|name| !is_type_name(&compact(name)))
        .map(|name| name.span)
        .collect()
}

/// The longest name `is_type_name` accepts.
const MAX_TYPE_NAME_LENGTH: usize = 20;

fn is_type_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && text.chars().count() <= MAX_TYPE_NAME_LENGTH
        && chars.all(|c| c.is_ascii_alphanumeric())
}
