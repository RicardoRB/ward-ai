//! `dictionary-keys-contains`: `dictionary.Keys.Contains(key)` and `dictionary.Values.Contains(value)`
//! on a dictionary, where `ContainsKey` and `ContainsValue` do the work without walking a
//! collection. The receiver of `Keys` or `Values` must be a known dictionary type: a `Keys` of a
//! type that is a list or another collection has no such method. A class of the project that derives
//! from a dictionary counts when it declares neither the collection nor its lookup. A call with a comparer is left
//! alone, because `ContainsKey` cannot take one.

use super::library::{as_call, core, is_type, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("dictionary-keys-contains", (KINDS, &[FactKind::Type, FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "simple_name", "argument_value"];
const DICTIONARIES: [&str; 8] = [
    "System.Collections.Generic.Dictionary",
    "System.Collections.Generic.IDictionary",
    "System.Collections.Generic.IReadOnlyDictionary",
    "System.Collections.Generic.SortedDictionary",
    "System.Collections.Generic.SortedList",
    "System.Collections.Concurrent.ConcurrentDictionary",
    "System.Collections.Immutable.ImmutableDictionary",
    "System.Collections.Immutable.ImmutableSortedDictionary",
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    found.extend(on_dictionary(node, types));
    node.children.iter().for_each(|c| visit(c, types, found));
}

fn on_dictionary(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<Span> {
    let call = as_call(node).filter(|call| call.name == "Contains" && call.args.len() == 1)?;
    let inherits = |at: &SyntaxNode| types.members_of(&at.span).is_some_and(|m| m.ancestors.iter().any(|a| DICTIONARIES.contains(&a.name.as_str())));
    let [dictionary, dot, member] = call.receiver.children.as_slice() else {
        // A bare `Keys` has facts only when it is the one the enclosing class inherits.
        let bare = core(call.receiver);
        return (bare.kind == "simple_name" && matches!(text(bare).as_str(), "Keys" | "Values") && inherits(bare)).then_some(node.span);
    };
    let collection = text(dot) == "." && matches!(text(member).as_str(), "Keys" | "Values");
    (collection && (DICTIONARIES.iter().any(|name| is_type(type_of(types, dictionary), name)) || inherits(dictionary))).then_some(node.span)
}
