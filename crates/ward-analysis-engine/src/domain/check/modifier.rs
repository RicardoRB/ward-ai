//! How one language spells its modifiers.
use std::collections::{BTreeMap, BTreeSet};

/// The node kinds that hold modifier tokens, and for each shared modifier name (such as `static`)
/// the token texts that mean it. A name without an entry means the token of that name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModifierTable {
    kinds: BTreeSet<String>,
    texts: BTreeMap<String, BTreeSet<String>>,
}

impl ModifierTable {
    /// A table with no modifier kinds, for rules that filter on no modifier.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// A table of `kinds` and the token `texts` of each modifier name.
    #[must_use]
    pub const fn new(kinds: BTreeSet<String>, texts: BTreeMap<String, BTreeSet<String>>) -> Self {
        Self { kinds, texts }
    }

    /// The kinds whose tokens count as modifiers and annotations.
    #[must_use]
    pub const fn kinds(&self) -> &BTreeSet<String> {
        &self.kinds
    }

    /// Whether the modifier `name` is among the token texts `present`.
    #[must_use]
    pub fn has(&self, present: &[String], name: &str) -> bool {
        self.texts.get(name).map_or_else(
            || present.iter().any(|text| text == name),
            |texts| present.iter().any(|text| texts.contains(text)),
        )
    }
}
