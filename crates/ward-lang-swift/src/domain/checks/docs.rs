//! `swift-missing-docs`, as `SwiftMissingDocsCheck` finds it: a `public` or `open` declaration,
//! or a case of such an enum, with no documentation comment right before it. Overrides, members of
//! types that inherit and declarations inside bodies are left out.
use super::comments::is_doc;
use super::trees::{descendants, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Private,
    FilePrivate,
    Internal,
    Public,
    Open,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Top,
    Type,
    Enum,
    Protocol,
    Extension,
}

#[derive(Clone, Copy)]
struct Owner {
    kind: Kind,
    level: Level,
}

fn keywords(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "class_declaration" => &["class", "actor"],
        "struct_declaration" => &["struct"],
        "enum_declaration" => &["enum"],
        "protocol_declaration" => &["protocol"],
        "extension_declaration" => &["extension"],
        "function_declaration" | "protocol_method_declaration" => &["func"],
        "initializer_declaration" | "protocol_initializer_declaration" => &["init"],
        "subscript_declaration" | "protocol_subscript_declaration" => &["subscript"],
        "variable_declaration" | "protocol_property_declaration" => &["var"],
        "constant_declaration" => &["let"],
        "typealias_declaration" => &["typealias"],
        "protocol_associated_type_declaration" => &["associatedtype"],
        _ => return None,
    })
}

fn owner_kind(kind: &str) -> Kind {
    match kind {
        "class_declaration" | "struct_declaration" => Kind::Type,
        "enum_declaration" => Kind::Enum,
        "protocol_declaration" => Kind::Protocol,
        "extension_declaration" => Kind::Extension,
        _ => Kind::Top,
    }
}

fn level(modifier: &str) -> Option<Level> {
    Some(match modifier {
        "private" => Level::Private,
        "fileprivate" => Level::FilePrivate,
        "internal" => Level::Internal,
        "public" => Level::Public,
        "open" => Level::Open,
        _ => return None,
    })
}

/// The finder of the rule.
#[must_use]
pub fn missing_docs(root: &SyntaxNode) -> Vec<Span> {
    let mut items = leaves(root);
    items.extend(descendants(root, "comment"));
    items.sort_by_key(|item| item.span.start_offset());
    let mut found = Vec::new();
    let top = Owner { kind: Kind::Top, level: Level::Internal };
    root.children.iter().for_each(|child| visit(child, top, &items, &mut found));
    found
}

fn visit(node: &SyntaxNode, owner: Owner, items: &[&SyntaxNode], found: &mut Vec<Span>) {
    if matches!(node.kind.as_str(), "code_block" | "closure_expression") {
        return;
    }
    if matches!(node.kind.as_str(), "union_style_enum_case_clause" | "raw_value_style_enum_case_clause") {
        if owner.kind == Kind::Enum && owner.level >= Level::Public {
            report(node, items, found);
        }
    } else if let Some(keywords) = keywords(&node.kind) {
        declaration(node, keywords, owner, items, found);
    } else {
        node.children.iter().for_each(|child| visit(child, owner, items, found));
    }
}

fn declaration(node: &SyntaxNode, keywords: &[&str], owner: Owner, items: &[&SyntaxNode], found: &mut Vec<Span>) {
    let mut modifiers = Vec::new();
    collect_until_keyword(node, keywords, &mut modifiers);
    let level = effective(owner, explicit_level(&modifiers));
    let kind = owner_kind(&node.kind);
    let member = level >= Level::Public && !modifiers.contains(&"override");
    if kind == Kind::Top {
        if member {
            report(node, items, found);
        }
    } else if !inherits(node) {
        if kind != Kind::Extension && member {
            report(node, items, found);
        }
        let inner = Owner { kind, level };
        node.children.iter().for_each(|child| visit(child, inner, items, found));
    }
}

fn report(node: &SyntaxNode, items: &[&SyntaxNode], found: &mut Vec<Span>) {
    let before = items.partition_point(|item| item.span.start_offset() < node.span.start_offset());
    if before == 0 || !is_doc(items[before - 1]) {
        found.push(node.span);
    }
}

fn effective(owner: Owner, explicit: Option<Level>) -> Level {
    match owner.kind {
        Kind::Top => explicit.unwrap_or(Level::Internal),
        Kind::Type | Kind::Enum => explicit.unwrap_or(owner.level.min(Level::Internal)),
        Kind::Protocol => owner.level,
        Kind::Extension => explicit.unwrap_or(owner.level),
    }
}

/// The first access level, unless it is a setter level such as `private(set)`.
fn explicit_level(modifiers: &[&str]) -> Option<Level> {
    (0..modifiers.len()).find_map(|i| level(modifiers[i]).filter(|_| modifiers.get(i + 1) != Some(&"(")))
}

/// The tokens before the declaration's keyword (`SwiftDeclarationTraits.modifiers`).
fn collect_until_keyword<'a>(node: &'a SyntaxNode, keywords: &[&str], tokens: &mut Vec<&'a str>) -> bool {
    if node.children.is_empty() {
        return match token(node) {
            Some(text) if node.kind != "comment" => keywords.contains(&text) || {
                tokens.push(text);
                false
            },
            _ => false,
        };
    }
    node.children.iter().any(|child| collect_until_keyword(child, keywords, tokens))
}

/// Whether the declaration names a supertype other than a `~Copyable`-style suppression
/// (`SwiftDeclarationTraits.inherits`).
fn inherits(node: &SyntaxNode) -> bool {
    node.children.iter().filter(|child| !is_body_or_generic(&child.kind)).any(|child| {
        if child.kind == "type_inheritance_clause" {
            descendants(child, "type_inheritance_item").iter().any(|item| leaves(item).first().and_then(|leaf| token(leaf)) != Some("~"))
        } else {
            inherits(child)
        }
    })
}

fn is_body_or_generic(kind: &str) -> bool {
    kind.ends_with("body") || kind.ends_with("members") || kind.starts_with("generic_")
}
