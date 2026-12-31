//! Checks of access levels and of the blank line between variables and other declarations.
use super::trees::{child, children, descendants, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const SINGLE: &[&str] = &[
    "function_declaration",
    "initializer_declaration",
    "subscript_declaration",
    "variable_declaration",
    "constant_declaration",
    "typealias_declaration",
    "protocol_declaration",
];
const TYPES: &[&str] = &[
    "class_declaration",
    "struct_declaration",
    "enum_declaration",
];
const OPAQUE: &[&str] = &["code_block", "closure_expression"];
const KEYWORDS: &[&str] = &[
    "class",
    "actor",
    "struct",
    "enum",
    "protocol",
    "typealias",
    "func",
    "init",
    "subscript",
    "var",
    "let",
];

/// `swift-explicit-acl`: a declaration without an access level, at its keyword. Members of a
/// private type are skipped; an extension with an access level checks none of its members.
#[must_use]
pub fn explicit_acl(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, true, &mut found);
    found
}

fn visit(node: &SyntaxNode, checked: bool, found: &mut Vec<Span>) {
    let kind = node.kind.as_str();
    if OPAQUE.contains(&kind) {
        return;
    }
    if SINGLE.contains(&kind) {
        report(node, checked, found);
    } else if TYPES.contains(&kind) {
        report(node, checked, found);
        descend(node, true, found);
    } else if kind == "extension_declaration" {
        descend(node, access_modifiers(node).is_empty(), found);
    } else {
        node.children
            .iter()
            .for_each(|child| visit(child, checked, found));
    }
}

fn descend(node: &SyntaxNode, checked: bool, found: &mut Vec<Span>) {
    let hidden = access_modifiers(node).iter().any(|modifier| {
        leaves(modifier)
            .first()
            .and_then(|leaf| token(leaf))
            .is_some_and(|text| matches!(text, "private" | "fileprivate"))
    });
    if !hidden {
        node.children
            .iter()
            .for_each(|child| visit(child, checked, found));
    }
}

fn report(declaration: &SyntaxNode, checked: bool, found: &mut Vec<Span>) {
    // An access level with a setter part (`private(set)`) does not set the declaration's own.
    let lacks = access_modifiers(declaration)
        .iter()
        .all(|m| m.children.len() > 1);
    if checked
        && lacks
        && let Some(keyword) = keyword(declaration)
    {
        found.push(keyword.span);
    }
}

pub(super) fn access_modifiers(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_modifiers(declaration, &mut found);
    found
}

fn collect_modifiers<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        let kind = child.kind.as_str();
        if kind == "access_level_modifier" {
            found.push(child);
        } else if kind == "declaration_modifiers"
            || kind == "declaration_modifier"
            || kind.ends_with("_head")
        {
            collect_modifiers(child, found);
        }
    }
}

fn keyword(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.children.is_empty() {
        return token(node)
            .filter(|text| KEYWORDS.contains(text))
            .map(|_| node);
    }
    node.children
        .iter()
        .filter(|child| {
            !matches!(
                child.kind.as_str(),
                "attributes" | "access_level_modifier" | "declaration_modifiers"
            ) && !OPAQUE.contains(&child.kind.as_str())
        })
        .find_map(keyword)
}

/// `swift-extension-access-modifier`: an extension with no access level whose members all carry the
/// same explicit one, so the level belongs on the extension.
#[must_use]
pub fn extension_access_modifier(root: &SyntaxNode) -> Vec<Span> {
    descendants(root, "extension_declaration")
        .into_iter()
        .filter(|extension| access_modifiers(extension).is_empty() && child(extension, "type_inheritance_clause").is_none())
        // `open` cannot go on an extension, and `private` there means `fileprivate`.
        .filter(|extension| shared_member_level(extension).is_some_and(|level| !matches!(level, "open" | "private")))
        .map(|extension| extension.span)
        .collect()
}

fn shared_member_level(extension: &SyntaxNode) -> Option<&str> {
    let mut shared: Option<&str> = None;
    for member in children(child(extension, "extension_body")?, "extension_member") {
        let declaration = child(member, "declaration")?.children.first()?;
        let level = access_modifiers(declaration)
            .into_iter()
            .find(|modifier| modifier.children.len() == 1)
            .and_then(|modifier| leaves(modifier).first().copied())
            .and_then(token)?;
        if shared.is_some_and(|seen| seen != level) {
            return None;
        }
        shared = Some(level);
    }
    shared
}

const BODIES: &[&str] = &[
    "class_body",
    "struct_body",
    "extension_body",
    "protocol_body",
    "union_style_enum",
    "raw_value_style_enum",
];

/// `swift-let-var-whitespace`: a variable next to another kind of declaration or statement with
/// no blank line between them, in a type body or outside any function.
#[must_use]
pub fn let_var_whitespace(root: &SyntaxNode) -> Vec<Span> {
    let block_comments: Vec<Span> = descendants(root, "comment")
        .into_iter()
        .filter(|comment| comment.span.end_line() > comment.span.start_line())
        .map(|comment| comment.span)
        .collect();
    let mut found = Vec::new();
    walk(root, true, &block_comments, &mut found);
    found
}

fn walk(node: &SyntaxNode, valid: bool, comments: &[Span], found: &mut Vec<Span>) {
    let kind = node.kind.as_str();
    let inside =
        !OPAQUE.contains(&kind) && (valid || BODIES.contains(&kind) || kind == "top_level");
    if BODIES.contains(&kind) {
        let mut members = Vec::new();
        collect_members(node, &mut members);
        check(&members, comments, found);
    } else if kind == "statements" && inside {
        check(&statements_of(node), comments, found);
    }
    node.children
        .iter()
        .for_each(|child| walk(child, inside, comments, found));
}

fn collect_members<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if child.kind.ends_with("_member") {
            out.push(child);
        } else if matches!(
            child.kind.as_str(),
            "union_style_enum_members" | "raw_value_style_enum_members"
        ) {
            collect_members(child, out);
        }
    }
}

fn statements_of(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    let mut current = node.children.first();
    while let Some(list) = current {
        current = None;
        for child in &list.children {
            if child.kind == "statement" {
                out.push(child);
            } else if child.kind == "statements_impl" {
                current = Some(child);
            }
        }
    }
    out
}

fn check(items: &[&SyntaxNode], comments: &[Span], found: &mut Vec<Span>) {
    for pair in items.windows(2) {
        let (item, next) = (unwrap(pair[0]), unwrap(pair[1]));
        if is_variable(item) != is_variable(next)
            && !is_macro(item)
            && !is_macro(next)
            && newlines_between(item, next, comments) < 2
        {
            found.push(next.span);
        }
    }
}

fn unwrap(item: &SyntaxNode) -> &SyntaxNode {
    let mut current = item;
    while let Some(first) = current.children.first() {
        let wrapper = matches!(
            current.kind.as_str(),
            "statement" | "declaration" | "protocol_member_declaration"
        ) || current.kind.ends_with("_member");
        if !wrapper {
            break;
        }
        current = first;
    }
    current
}

fn is_variable(item: &SyntaxNode) -> bool {
    matches!(
        item.kind.as_str(),
        "variable_declaration" | "constant_declaration" | "protocol_property_declaration"
    )
}

fn is_macro(item: &SyntaxNode) -> bool {
    let mut current = item;
    while let Some(first) = current.children.first() {
        current = first;
    }
    token(current) == Some("#")
}

fn newlines_between(item: &SyntaxNode, next: &SyntaxNode, comments: &[Span]) -> usize {
    let newlines = next.span.start_line().saturating_sub(item.span.end_line());
    if newlines < 2 {
        return newlines;
    }
    let inside: usize = comments
        .iter()
        .filter(|c| {
            c.start_offset() >= item.span.end_offset() && c.end_offset() <= next.span.start_offset()
        })
        .map(|c| c.end_line() - c.start_line())
        .sum();
    newlines.saturating_sub(inside)
}
