//! The facts the scans read of one file. All of them come from the path and the text of the file
//! alone, so they can be kept between runs; the module names of a file are not among them, because
//! they depend on the other files of the run.

use super::super::{declared_never, import_aliases, top_level_class_bases};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::regex::{Builtin, StdBuiltin};

const NEVER_ANNOTATION: &str =
    "->\\s*['\"]?(?:\\w+\\.)*(?:NoReturn|Never)\\b|\\bimport\\b[^\\n]*\\b(?:NoReturn|Never)\\b";

/// The patterns that find the `Words` of a file, compiled once.
static PATTERNS: LazyLock<WordPatterns> = LazyLock::new(WordPatterns::new);

/// The words of a file that decide whether a scan reads it, found in its text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    /// Those between the parentheses of a class header.
    pub class_bases: BTreeSet<String>,
    /// Those after `import`, on its line or in its parentheses.
    pub imported: BTreeSet<String>,
    /// Whether an annotation or an import may say that a function never returns.
    pub never_annotated: bool,
}

/// What a parsed file declares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declared {
    /// The bases of the classes defined directly in the module, by class name.
    pub classes: BTreeMap<String, Vec<String>>,
    /// The top-level functions annotated as never returning.
    pub never: BTreeSet<String>,
    /// What each name an import binds stands for.
    pub imports: BTreeMap<String, String>,
}

/// The facts of one file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitFacts {
    /// The words of its text.
    pub words: Words,
    /// None until a scan has parsed the file without diagnostics. Facts without it say nothing
    /// about whether the file parses.
    pub declared: Option<Declared>,
}

impl UnitFacts {
    /// The facts that the text of a file gives, before it is parsed.
    #[must_use]
    pub fn of_text(text: &str) -> Self {
        Self { words: PATTERNS.of(text), declared: None }
    }
}

impl Declared {
    /// What `unit`, whose tree is `tree`, declares.
    #[must_use]
    pub fn of(unit: &SourceUnit, tree: &SyntaxNode) -> Self {
        let imports = import_aliases(tree, Some(unit.path()));
        Self {
            classes: top_level_class_bases(tree).into_iter().collect(),
            never: declared_never(tree, &imports).into_iter().collect(),
            imports: imports.into_iter().collect(),
        }
    }
}

/// The patterns of the headers, imports and annotations of a file.
struct WordPatterns {
    header: StdBuiltin,
    imports: [StdBuiltin; 2],
    never: Builtin,
}

impl WordPatterns {
    fn new() -> Self {
        Self {
            header: StdBuiltin::new(r"(?m)^[ \t]*class[ \t]+\w+[ \t]*\(([^)]*)"),
            imports: [StdBuiltin::new(r"\bimport\b([^\n(]*)"), StdBuiltin::new(r"\bimport\s*\(([^)]*)")],
            never: Builtin::new(NEVER_ANNOTATION),
        }
    }

    fn of(&self, text: &str) -> Words {
        let mut imported = BTreeSet::new();
        self.imports.iter().for_each(|pattern| add_words(pattern, text, &mut imported));
        let mut class_bases = BTreeSet::new();
        add_words(&self.header, text, &mut class_bases);
        Words { class_bases, imported, never_annotated: self.never.is_match(text) }
    }
}

/// Adds to `words` those in the first group of each match of `pattern`.
fn add_words(pattern: &StdBuiltin, text: &str, words: &mut BTreeSet<String>) {
    for group in pattern.captures_iter(text).filter_map(|found| found.get(1)) {
        let found = group.as_str().split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|word| !word.is_empty());
        for word in found {
            if !words.contains(word) {
                words.insert(word.to_owned());
            }
        }
    }
}
