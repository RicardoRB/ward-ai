//! `IntoIterator` of a reference to a type that only the crate sees: an `iter` method that nothing calls would be dead
//! code there.
use crate::domain::trees::{all, child, find, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The implementations of the file whose type the file declares without `pub`.
pub fn private_iterables(root: &SyntaxNode) -> Vec<Span> {
    let private: BTreeSet<String> = all(root, "item")
        .into_iter()
        .filter_map(|item| child(item, "visItem"))
        .filter(|visible| child(visible, "visibility").is_none_or(|v| text(v) != "pub"))
        .filter_map(|visible| {
            let definition = ["struct_", "enumeration", "union_"].iter().find_map(|kind| child(visible, kind))?;
            find(definition, "identifier").map(text)
        })
        .collect();
    all(root, "traitImpl")
        .into_iter()
        .filter(|block| {
            child(block, "type_").is_some_and(|on| {
                let written = text(on);
                let value = written.trim_start_matches('&');
                let name = value.split('<').next().unwrap_or_default();
                private.iter().any(|one| name.ends_with(one.as_str()) && !name.contains("::"))
            })
        })
        .map(|block| block.span)
        .collect()
}
