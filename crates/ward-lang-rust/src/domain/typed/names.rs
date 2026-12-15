//! Names the type that a Rust type or a creating expression states: its last path segment without
//! generic arguments. A slice, array, `Vec` or `VecDeque` is [`SEQUENCE`], and a type the source
//! does not state is [`UNKNOWN`]. Written type text has no whitespace.
use super::ascii;
use crate::domain::trees::{child, children, find, name, text};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The type of a slice, array, `Vec` or `VecDeque`.
pub const SEQUENCE: &str = "<sequence>";
/// The type of a value whose type the source does not state.
pub const UNKNOWN: &str = "";

static LEADING: LazyLock<StdBuiltin> = LazyLock::new(|| ascii(r"^&(?:mut)?"));
static LIFETIME: LazyLock<StdBuiltin> = LazyLock::new(|| ascii(r"^'\w+"));
static NAME: LazyLock<StdBuiltin> = LazyLock::new(|| ascii(r"^(?:\w+::)*(\w+)"));
static CREATION: LazyLock<StdBuiltin> = LazyLock::new(|| ascii(r"^([A-Z]\w*)::\w+\("));

/// Classifies the written type `text`, looking through references.
pub fn classify(text: &str) -> String {
    let bare = bare(text);
    if bare.starts_with('[') {
        return SEQUENCE.to_owned();
    }
    NAME.captures(&bare).map_or_else(
        || UNKNOWN.to_owned(),
        |name| {
            let ty = &name[1];
            if ty == "Vec" || ty == "VecDeque" {
                SEQUENCE.to_owned()
            } else {
                ty.to_owned()
            }
        },
    )
}

/// The written type of the expression that creates a value, when it states what it creates.
pub fn of_creation(expression: &SyntaxNode) -> String {
    let full = text(expression);
    let text = LEADING.replace(&full, "");
    if text.starts_with("vec!") || text.starts_with('[') {
        return "Vec".to_owned();
    }
    CREATION
        .captures(&text)
        .map_or_else(|| UNKNOWN.to_owned(), |ty| ty[1].to_owned())
}

/// The written type that the `type_` child of `node` states, or unknown.
pub fn declared_text(node: &SyntaxNode) -> String {
    child(node, "type_").map_or_else(|| UNKNOWN.to_owned(), text)
}

/// The type that the `type_` child of `node` states, or [`UNKNOWN`].
pub fn declared(node: &SyntaxNode) -> String {
    child(node, "type_").map_or_else(|| UNKNOWN.to_owned(), |ty| classify(&text(ty)))
}

/// The first path segment of the type of an `impl`, or empty.
pub fn impl_type(node: &SyntaxNode) -> String {
    children(node, "type_")
        .next()
        .and_then(|ty| find(ty, "typePathSegment"))
        .and_then(|segment| find(segment, "identifier"))
        .map(name)
        .unwrap_or_default()
}

/// The name a trait declares, or `outer` when it has none.
pub fn trait_name(trait_: &SyntaxNode, outer: &str) -> String {
    child(trait_, "identifier").map_or_else(|| outer.to_owned(), name)
}

/// Whether `node` is an `impl` block.
pub fn is_impl(node: &SyntaxNode) -> bool {
    node.kind == "inherentImpl" || node.kind == "traitImpl"
}

/// The written type of the items of the collection type `text`, or unknown.
pub fn element(text: &str) -> String {
    let bare = bare(text);
    if bare.starts_with('[') {
        return until_top_level(&bare[1..bare.len() - 1], ';').to_owned();
    }
    let Some(open) = bare.find('<') else {
        return UNKNOWN.to_owned();
    };
    if classify(&bare) != SEQUENCE || !bare.ends_with('>') {
        return UNKNOWN.to_owned();
    }
    until_top_level(&bare[open + 1..bare.len() - 1], ',').to_owned()
}

/// The first top-level part of `text` that ends at `separator`.
pub fn until_top_level(text: &str, separator: char) -> &str {
    let mut depth = 0_i32;
    for (index, c) in text.char_indices() {
        match c {
            '<' | '[' | '(' => depth += 1,
            '>' | ']' | ')' => depth -= 1,
            _ if c == separator && depth == 0 => return &text[..index],
            _ => {}
        }
    }
    text
}

fn bare(text: &str) -> String {
    let mut result = text.to_owned();
    while result.starts_with('&') {
        let stripped = LEADING.replace(&result, "").into_owned();
        result = LIFETIME.replace(&stripped, "").into_owned();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{SEQUENCE, classify, element};

    #[test]
    fn classifies_written_types_and_their_items() {
        assert_eq!(classify("&mutVec<u8>"), SEQUENCE);
        assert_eq!(classify("std::collections::HashMap<K,V>"), "HashMap");
        assert_eq!(element("&[String;3]"), "String");
        assert_eq!(element("Vec<Vec<u8>>"), "Vec<u8>");
        assert_eq!(element("HashMap<K,V>"), "");
    }
}
