//! Collects the entries of one mapping: rejects duplicate keys and applies `<<` merges.

use super::nodes;
use super::source::{Fail, Res, Source};
use super::syntax;
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const MERGE_LIST_MESSAGE: &str = "a merge key needs a list of mappings";

/// The entries of a mapping read so far.
#[derive(Default)]
pub(super) struct Entries {
    entries: Vec<SyntaxNode>,
    index: HashMap<String, usize>,
    merged: HashSet<String>,
}

fn key_name(entry: &SyntaxNode) -> String {
    entry
        .children
        .first()
        .and_then(|key| key.fields.get(syntax::VALUE))
        .cloned()
        .unwrap_or_default()
}

impl Entries {
    pub(super) fn add(&mut self, src: &Source, key: SyntaxNode, value: SyntaxNode) -> Res<()> {
        let name = key.fields.get(syntax::VALUE).cloned().unwrap_or_default();
        let at = self.index.get(&name).copied();
        let key_span = key.span;
        let entry = nodes::entry(key, value);
        match at {
            None => {
                self.index.insert(name, self.entries.len());
                self.entries.push(entry);
            }
            Some(position) if self.merged.remove(&name) => self.entries[position] = entry,
            Some(position) => {
                let first = src.line(self.entries[position].span.start_offset());
                let message = format!(
                    "duplicate key '{name}' (lines {first} and {})",
                    key_span.start_line()
                );
                return Err(Fail::new(message, key_span.start_offset()));
            }
        }
        Ok(())
    }

    /// Applies a `<<` merge of a mapping, or of a list of mappings, at offset `at`.
    pub(super) fn merge(&mut self, source: &SyntaxNode, at: usize) -> Res<()> {
        match source.kind.as_str() {
            syntax::OBJECT => {
                source.children.iter().for_each(|entry| self.merge_entry(entry));
                Ok(())
            }
            syntax::ARRAY => source
                .children
                .iter()
                .try_for_each(|item| self.merge(require_object(item, at)?, at)),
            _ => Err(Fail::new(
                "a merge key needs a mapping or a list of mappings",
                at,
            )),
        }
    }

    /// The mapping of the entries, written over `whole` or, when none, from the first start to the
    /// last end.
    pub(super) fn build(self, whole: Option<Span>) -> SyntaxNode {
        let span = whole.unwrap_or_else(|| self.covering());
        nodes::object(self.entries, span)
    }

    /// The region from the earliest start to the latest end; merged entries may lie before the
    /// entries written after them.
    fn covering(&self) -> Span {
        let first = self.entries.iter().map(|entry| &entry.span).min_by_key(|s| s.start_offset());
        let last = self.entries.iter().map(|entry| &entry.span).max_by_key(|s| s.end_offset());
        // a `<<` merge of an earlier mapping can put the last before the first
        match (first, last) {
            (Some(first), Some(last)) => first.through(*last),
            _ => Span::NOWHERE,
        }
    }

    fn merge_entry(&mut self, entry: &SyntaxNode) {
        let name = key_name(entry);
        if !self.index.contains_key(&name) {
            self.index.insert(name.clone(), self.entries.len());
            self.entries.push(entry.clone());
            self.merged.insert(name);
        }
    }
}

fn require_object(item: &SyntaxNode, at: usize) -> Res<&SyntaxNode> {
    if item.kind == syntax::OBJECT {
        Ok(item)
    } else {
        Err(Fail::new(MERGE_LIST_MESSAGE, at))
    }
}
