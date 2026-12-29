//! What the names of a module stand for: its imports, relative ones included, and the type that a
//! call or an annotation names.

use super::imports::references;
use super::origins::{Origins, annotation_words};
use crate::domain::syntax::{is_identifier, text, tokens};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The words of `name as local`.
const ALIASED: [&str; 3] = ["name", "as", "local"];

/// The type of a name, when one type is known for it.
pub(super) type Typed = Option<String>;

/// The names of a module, as its imports resolve them.
pub(super) struct Names<'o> {
    origins: &'o Origins,
    relative: BTreeMap<String, String>,
}

impl<'o> Names<'o> {
    pub(super) fn of(tree: &SyntaxNode, origins: &'o Origins) -> Self {
        Self { origins, relative: relative_imports(tree) }
    }

    /// Whether an import, absolute or relative, binds `root`.
    pub(super) fn is_imported(&self, root: &str) -> bool {
        self.origins.is_imported(root) || self.relative.contains_key(root)
    }

    pub(super) fn resolve(&self, written: &str) -> String {
        let (head, rest) = written.find('.').map_or((written, ""), |at| written.split_at(at));
        self.relative.get(head).map_or_else(|| self.origins.resolve(written), |module| format!("{module}{rest}"))
    }

    /// The one type an annotation names: `Type`, `Type | None`, `Optional[Type]`, also as a string.
    pub(super) fn annotated(&self, annotation: &SyntaxNode) -> Typed {
        let words = tokens(annotation).into_iter().flat_map(|token| annotation_words(text(token)));
        // A string annotation may quote a type inside it, as `'Optional["Type"]'`.
        let mut words: Vec<&str> = words.filter(|word| !matches!(*word, "\"" | "'")).collect();
        let optional = words.iter().position(|word| *word == "[").filter(|at| words[..*at].last() == Some(&"Optional"));
        if let Some(open) = optional
            && words.last() == Some(&"]")
        {
            words = words[open + 1..words.len() - 1].to_vec();
        }
        let mut named = words.split(|word| *word == "|").filter(|part| *part != ["None"]);
        let (first, second) = (named.next()?, named.next());
        (second.is_none() && is_dotted(first)).then(|| self.resolve(&first.concat()))
    }

    /// The callee of a value that is one call of a dotted name, as `package.Type(arguments)`.
    pub(super) fn call_of(&self, value: &SyntaxNode) -> Typed {
        let words: Vec<&str> = tokens(value).into_iter().map(text).collect();
        called(&words).map(|callee| self.resolve(&callee))
    }
}

/// The names that relative imports bind, each with its dotted module path after the dots.
fn relative_imports(tree: &SyntaxNode) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    collect_relative(tree, &mut found);
    found
}

fn collect_relative(node: &SyntaxNode, found: &mut BTreeMap<String, String>) {
    if node.kind == "import_from" {
        relative_statement(node, found);
        return;
    }
    node.children.iter().for_each(|child| collect_relative(child, found));
}

fn relative_statement(node: &SyntaxNode, found: &mut BTreeMap<String, String>) {
    for reference in references(node) {
        let parts: Vec<&str> = reference.specifier.split(':').collect();
        let ["from", level, module, name] = parts.as_slice() else { continue };
        if *level == "0" || *name == "*" {
            continue;
        }
        let local = alias_of(node, name);
        let dotted = if module.is_empty() { format!(".{name}") } else { format!(".{module}.{name}") };
        found.insert(local, dotted);
    }
}

/// The local name an imported `name` gets: what follows its `as`, or the name itself.
fn alias_of(statement: &SyntaxNode, name: &str) -> String {
    let words: Vec<&str> = tokens(statement).into_iter().map(text).collect();
    let after_import = words.iter().position(|w| *w == "import").map_or(0, |at| at + 1);
    let imported = &words[after_import..];
    imported
        .windows(ALIASED.len())
        .find_map(|window| match window {
            [written, keyword, local] if *written == name && *keyword == ALIASED[1] => Some(*local),
            _ => None,
        })
        .unwrap_or(name)
        .to_owned()
}

/// Whether `words` are names joined by dots.
pub(super) fn is_dotted(words: &[&str]) -> bool {
    words.len() % 2 == 1 && words.iter().enumerate().all(|(at, word)| if at % 2 == 1 { *word == "." } else { is_identifier(word) })
}

/// The dotted callee when `words` are exactly one call of it, `callee(...)`.
pub(super) fn called(words: &[&str]) -> Option<String> {
    let open = words.iter().position(|word| *word == "(")?;
    let mut depth = 0_usize;
    let close = words.iter().enumerate().skip(open).find_map(|(at, word)| {
        match *word {
            "(" => depth += 1,
            ")" => depth = depth.saturating_sub(1),
            _ => {}
        }
        (depth == 0).then_some(at)
    })?;
    (close == words.len() - 1 && is_dotted(&words[..open])).then(|| words[..open].concat())
}
