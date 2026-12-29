//! Where the names of a module come from, read from its imports: an imported name, a name bound
//! to a call of an imported class (`login = LoginManager()`), and the bases of a class once an
//! import has told what each stands for.
//!
//! shortcut: the reading is per file and ignores scopes, so a name bound to an imported call in
//! one function counts in the whole file; upgrade by reading the scope of each binding.

use crate::domain::syntax::ASSIGNMENT_PARTS;
use crate::domain::flow::{Aliases, import_aliases, resolve_import};
use crate::domain::syntax::{is_identifier, text, tokens};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Marks the bases of a class in the `detail` of its symbol; the names follow, separated by commas.
pub const BASES_PREFIX: &str = "bases:";

/// The absolute imports of a module, and the names it binds to a call of an imported callable.
pub struct Origins {
    imports: Aliases,
    built: BTreeMap<String, String>,
}

impl Origins {
    /// The origins of the names of the module `tree`.
    #[must_use]
    pub fn of(tree: &SyntaxNode) -> Self {
        let imports = import_aliases(tree, None);
        let mut built = BTreeMap::new();
        collect_built(tree, &imports, &mut built);
        Self { imports, built }
    }

    /// The dotted name `written` stands for once its first part is resolved through an import.
    #[must_use]
    pub fn resolve(&self, written: &str) -> String {
        resolve_import(written, &self.imports).unwrap_or_else(|| written.to_owned())
    }

    /// Whether `root` is a name an absolute import binds.
    #[must_use]
    pub fn is_imported(&self, root: &str) -> bool {
        self.imports.contains_key(root)
    }

    /// Whether `root` is bound to a call of an imported callable, as `app = typer.Typer()`.
    #[must_use]
    pub fn is_built(&self, root: &str) -> bool {
        self.built.contains_key(root)
    }

    /// The dotted callable that `root` is bound to a call of, as `requests.Session` for
    /// `session = requests.Session()`.
    #[must_use]
    pub fn built_from(&self, root: &str) -> Option<&str> {
        self.built.get(root).map(String::as_str)
    }

    /// The top-level module that supplies the object `root` names, when an absolute import does:
    /// the root is an imported name, or is bound to a call of one.
    #[must_use]
    pub fn module_of(&self, root: &str) -> Option<String> {
        let dotted = self.imports.get(root).or_else(|| self.built.get(root))?;
        dotted.split('.').next().map(str::to_owned)
    }
}

/// The words of an annotation token: a string annotation is read as the code it spells.
pub(super) fn annotation_words(token: &str) -> Vec<&str> {
    let quotes = ['"', '\''];
    let Some(mut rest) = token.strip_prefix(quotes).and_then(|inside| inside.strip_suffix(quotes)) else {
        return vec![token];
    };
    let mut found = Vec::new();
    while let Some(first) = rest.trim_start().chars().next() {
        rest = rest.trim_start();
        let name = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
        let (word, after) = rest.split_at(name.max(first.len_utf8()));
        found.push(word);
        rest = after;
    }
    found
}

fn collect_built(node: &SyntaxNode, imports: &Aliases, built: &mut BTreeMap<String, String>) {
    if let Some((name, callee)) = call_binding(node)
        && let Some(resolved) = resolve_import(&callee, imports)
    {
        built.insert(name, resolved);
    }
    node.children
        .iter()
        .for_each(|child| collect_built(child, imports, built));
}

/// The name and the dotted callee of `name = callee(...)`.
fn call_binding(node: &SyntaxNode) -> Option<(String, String)> {
    if node.kind != "expr_stmt" || node.children.len() < ASSIGNMENT_PARTS || text(&node.children[1]) != "=" {
        return None;
    }
    let target = tokens(&node.children[0]);
    let [name] = target[..] else {
        return None;
    };
    let callee = callee_of(&node.children[2])?;
    is_identifier(text(name)).then(|| (text(name).to_owned(), callee))
}

/// The dotted callee of a call written as `callee(...)`.
fn callee_of(value: &SyntaxNode) -> Option<String> {
    let words: Vec<&str> = tokens(value).into_iter().map(text).collect();
    let open = words.iter().position(|word| *word == "(")?;
    let callee = &words[..open];
    let dotted = callee.iter().enumerate().all(|(at, word)| {
        if at % 2 == 1 { *word == "." } else { is_identifier(word) }
    });
    (dotted && callee.len() % 2 == 1).then(|| callee.concat())
}
