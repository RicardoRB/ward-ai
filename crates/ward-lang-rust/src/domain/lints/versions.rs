//! The Rust version that the form a match advises needs, for the rules whose forms came in
//! different releases. A rule with one form states it as `min-target-version` of its row. The
//! finding is left out only where the package states a lower `rust-version`.
use super::structs;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;
use std::collections::BTreeSet;

/// What the matched code `text` needs, numbered as `rust-version` is (1.63 is 163), or 0. The
/// text has no white space.
pub type Need = fn(text: &str, declared: &BTreeSet<String>) -> u32;

const RUST_1_13: u32 = 113;
const RUST_1_22: u32 = 122;
const RUST_1_41: u32 = 141;
const RUST_1_47: u32 = 147;
const RUST_1_54: u32 = 154;
const RUST_1_62: u32 = 162;
const RUST_1_63: u32 = 163;

struct Needing {
    inner: Box<dyn RuleCheck>,
    need: Need,
}

/// The check `inner` with what `need` says of each match.
pub fn needing(inner: Box<dyn RuleCheck>, need: Need) -> Box<dyn RuleCheck> {
    Box::new(Needing { inner, need })
}

impl RuleCheck for Needing {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let found = self.inner.matches(root, unit);
        if found.is_empty() {
            return found;
        }
        // Where each code point starts, found once: a file may hold thousands of matches.
        let starts: Vec<usize> = unit.text().char_indices().map(|(at, _)| at).chain([unit.text().len()]).collect();
        let written = |span: Span| {
            let code = unit.text().get(*starts.get(span.start_offset())?..*starts.get(span.end_offset())?)?;
            Some(code.chars().filter(|one| !one.is_whitespace()).collect::<String>())
        };
        let declared = structs::declared_types(root);
        found
            .into_iter()
            .map(|one| {
                let needed = one.span.and_then(written).map_or(0, |code| (self.need)(&code, &declared));
                one.with_target_needed(needed)
            })
            .collect()
    }
}

const fn when(holds: bool, version: u32) -> u32 {
    if holds { version } else { 0 }
}

/// `TAU` came in 1.47; `PI` and `E` are as old as the language.
pub fn tau_constant(text: &str, _: &BTreeSet<String>) -> u32 {
    when(text.starts_with("6.28"), RUST_1_47)
}

/// `clone_into`, in place of an assigned `to_owned()`, came in 1.63; `clone_from` is older.
pub fn clone_into(text: &str, _: &BTreeSet<String>) -> u32 {
    when(text.ends_with(".to_owned()"), RUST_1_63)
}

/// `?` came in 1.13 for a `Result` and in 1.22 for an `Option`.
pub fn question_mark_of_option(text: &str, _: &BTreeSet<String>) -> u32 {
    if text.contains("=>returnNone") { RUST_1_22 } else { RUST_1_13 }
}

/// `bool::then_some`, in place of `then` with a constant, came in 1.62. `unwrap_or` and `ok_or`
/// are older.
pub fn then_some(text: &str, _: &BTreeSet<String>) -> u32 {
    let last = |call: &str| text.rfind(call);
    when(last(".then(||") > last(".unwrap_or_else(||").max(last(".ok_or_else(||")), RUST_1_62)
}

/// `into_keys` and `into_values` came in 1.54; `keys` and `values` are older.
pub fn into_keys(text: &str, _: &BTreeSet<String>) -> u32 {
    let last = |call: &str| text.rfind(call);
    when(last(".into_iter()") > last(".iter()").max(last(".iter_mut()")), RUST_1_54)
}

/// Before 1.41 a crate could not implement `From` for a type of another crate, so there only an
/// `Into` impl compiled.
pub fn from_of_foreign_type(text: &str, declared: &BTreeSet<String>) -> u32 {
    let header = text.split_once('{').map_or(text, |(header, _)| header);
    let Some((_, target)) = header.rsplit_once(">for") else { return 0 };
    let own = ["crate::", "self::", "super::"].iter().any(|prefix| target.starts_with(prefix));
    let name = target.split(|one: char| !(one.is_alphanumeric() || one == '_')).next().unwrap_or_default();
    when(!own && !declared.contains(name), RUST_1_41)
}
