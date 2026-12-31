//! The excuse of a rule about an iterator adapter that other types, such as a `Stream`, also have.
use super::{Place, at_places, place};
use crate::domain::trees::{all, child, find, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The methods of the standard library that make an iterator.
const SOURCES: [&str; 30] = [
    "iter", "iter_mut", "into_iter", "drain", "chars", "char_indices", "bytes", "lines", "split", "splitn", "rsplit",
    "split_terminator", "split_whitespace", "split_ascii_whitespace", "matches", "match_indices", "windows", "chunks",
    "chunks_exact", "rchunks", "values", "values_mut", "into_values", "keys", "into_keys", "encode_utf16",
    "components", "ancestors", "successors", "rmatch_indices",
];

/// The adapters that an iterator and a stream both have: what they are called on decides.
const ADAPTERS: [&str; 20] = [
    "map", "filter", "filter_map", "enumerate", "zip", "chain", "rev", "skip", "take", "skip_while", "take_while",
    "map_while", "flat_map", "flatten", "copied", "cloned", "inspect", "peekable", "step_by", "fuse",
];

/// Whether the source shows that `expression`, in `function`, is an iterator. `depth` bounds the names followed.
fn iterator(expression: &SyntaxNode, function: Option<&SyntaxNode>, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else { return false };
    match expression.children.as_slice() {
        [only] if only.kind == "pathExpression" => bound(&text(only), function, depth),
        [only] => iterator(only, function, depth),
        [open, inner, close] if text(open) == "(" && text(close) == ")" => iterator(inner, function, depth),
        [receiver, dot, segment, ..] if text(dot) == "." && segment.kind == "pathExprSegment" => {
            let method = find(segment, "identifier").map(name).unwrap_or_default();
            SOURCES.contains(&method.as_str())
                || ADAPTERS.contains(&method.as_str()) && iterator(receiver, function, depth)
        }
        [callee, open, ..] if text(open) == "(" => {
            let callee = text(callee);
            ["iter::", "std::iter::", "core::iter::"].iter().any(|path| callee.starts_with(path))
        }
        _ => expression.children.iter().any(|one| matches!(text(one).as_str(), ".." | "..=")),
    }
}

/// Whether the name is a parameter of an iterator type, or a local bound to an iterator.
fn bound(written: &str, function: Option<&SyntaxNode>, depth: usize) -> bool {
    let Some(function) = function else { return false };
    let binds = |pattern: Option<&SyntaxNode>| pattern.is_some_and(|one| text(one).trim_start_matches("mut") == written);
    let parameter = all(function, "functionParamPattern").into_iter().any(|one| {
        binds(child(one, "pattern")) && child(one, "type_").is_some_and(|ty| text(ty).contains("Iterator"))
    });
    parameter
        || all(function, "letStatement").into_iter().any(|one| {
            binds(child(one, "patternNoTopAlt"))
                && child(one, "expression").is_some_and(|value| iterator(value, Some(function), depth))
        })
}

/// `filter_map` of a receiver that is not shown to be an iterator: a `Stream` has the adapter too.
pub fn filter_map_bool_then(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let Some(receiver) = node.children.first().filter(|_| node.kind == "expression" && node.children.len() > 1)
        else {
            return;
        };
        let function = above.iter().rev().find(|one| one.kind == "function_").copied();
        if !iterator(receiver, function, SOURCES.len()) {
            excused.insert(place(node));
        }
    });
    excused
}
