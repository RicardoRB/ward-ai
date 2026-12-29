//! Finds, by the text of the Java units, which files name a type after `extends` or `implements`,
//! and which files bind a type from the request with a `@RequestBody` or `@ModelAttribute`
//! parameter (the getters of such a type are assumed sources), by the simple name of that type.
//! It over-approximates (a comment can match), which only widens the files a taint run reads; the
//! supertype graphs of the lowering decide the dispatch.

use crate::domain::regex::JavaRegex;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SourceUnit;

const JAVA: &str = ".java";
const CLAUSE: &str = r"\b(?:extends|implements)\s+([\w$.,\s<>?]+?)\s*(?:\{|\bimplements\b|\bpermits\b)";
const BINDING: &str = r"@(?:RequestBody|ModelAttribute)\b(?:\([^)]*\))?\s+(?:(?:@[\w.]+(?:\([^)]*\))?|final)\s+)*([\w$]+)";
const NAME: &str = r"([\w$]+)\s*(?:<[^>]*>)?\s*(?:,|$)";

static PATTERNS: LazyLock<Option<Patterns>> = LazyLock::new(Patterns::new);

/// The patterns of the index, compiled once.
struct Patterns {
    clause: JavaRegex,
    binding: JavaRegex,
    name: JavaRegex,
}

impl Patterns {
    fn new() -> Option<Self> {
        Some(Self {
            clause: JavaRegex::new(CLAUSE).ok()?,
            binding: JavaRegex::new(BINDING).ok()?,
            name: JavaRegex::new(NAME).ok()?,
        })
    }

    fn names(&self, text: &str) -> BTreeSet<String> {
        self.clause
            .captures_all(text)
            .iter()
            .filter_map(|clause| clause.get(1))
            .flat_map(|written| {
                let plain = Patterns::plain(written);
                self.name.captures_all(&plain).iter().filter_map(|name| name.get(1).map(str::to_owned)).collect::<Vec<_>>()
            })
            .collect()
    }

    fn bound(&self, text: &str) -> BTreeSet<String> {
        self.binding.captures_all(text).iter().filter_map(|binding| binding.get(1).map(str::to_owned)).collect()
    }

    /// The written supertypes with no generics, no white space and no package qualifier.
    fn plain(written: &str) -> String {
        let compact: String = without_generics(written).split_whitespace().collect();
        compact.split(',').map(simple).collect::<Vec<_>>().join(",")
    }
}

/// `text` without its innermost `<...>` groups, repeated until none is left.
fn without_generics(text: &str) -> String {
    let mut text = text.to_owned();
    let mut from = 0;
    while let Some(close) = text[from..].find('>').map(|at| from + at) {
        match text[from..close].rfind('<') {
            Some(open) => {
                text.replace_range(from + open..=close, "");
                from = 0;
            }
            None => from = close + 1,
        }
    }
    text
}

/// The simple names of the types that a Java file extends, implements or binds; none for another
/// file.
pub(super) fn names_of(unit: &SourceUnit) -> BTreeSet<String> {
    let Some(patterns) = PATTERNS.as_ref().filter(|_| unit.path().ends_with(JAVA)) else {
        return BTreeSet::new();
    };
    let mut names = patterns.names(unit.text());
    names.extend(patterns.bound(unit.text()));
    names
}

/// Maps each simple supertype name to the paths of the Java files that extend or implement it.
/// `stored` gives the names of the files that have them already, by path (see [`names_of`]).
pub(super) fn index<'a>(units: impl Iterator<Item = &'a SourceUnit>, stored: &BTreeMap<String, BTreeSet<String>>) -> BTreeMap<String, BTreeSet<String>> {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for unit in units.filter(|unit| unit.path().ends_with(JAVA)) {
        let names = stored.get(unit.path()).map_or_else(|| Cow::Owned(names_of(unit)), Cow::Borrowed);
        for name in names.iter() {
            found.entry(name.clone()).or_default().insert(unit.path().to_owned());
        }
    }
    found
}

/// The last segment of a declared type name, so `Outer.Inner` is `Inner`.
pub(super) fn simple(declared: &str) -> &str {
    declared.rsplit('.').next().unwrap_or(declared)
}
