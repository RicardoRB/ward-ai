//! The type arguments before a tagged template (``tag<T>`x` ``), which a repair hides from
//! tree-sitter and the builder reads again from the original text.

use tree_sitter::{Node, Parser};

/// Parses the type argument list `text[lt..=gt]` alone, as `_<...>()` at the same offsets, and calls
/// `use_node` with its `type_arguments` node while the tree lives. `None` when it is no type
/// argument list.
pub(super) fn with_type_arguments<R>(
    text: &str,
    lt: usize,
    gt: usize,
    use_node: impl FnOnce(Node) -> R,
) -> Option<R> {
    if lt == 0 {
        return None;
    }
    let source = text.as_bytes();
    let mut probe: Vec<u8> = source[..=gt]
        .iter()
        .map(|b| if matches!(b, b'\n' | b'\r') { *b } else { b' ' })
        .collect();
    probe[lt - 1] = b'_';
    probe[lt..=gt].copy_from_slice(&source[lt..=gt]);
    probe.extend_from_slice(b"();");
    let probe = String::from_utf8(probe).ok()?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
        .ok()?;
    let tree = parser.parse(&probe, None)?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let call = root.named_child(0)?.named_child(0)?;
    let arguments = call.child_by_field_name("type_arguments")?;
    Some(use_node(arguments))
}
