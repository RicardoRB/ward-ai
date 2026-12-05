//! The imports of one file, as `NodeImports` reads them: named, default and namespace imports and
//! `require()` bindings, with the module and the imported name of each local name.
//!
//! shortcut: a binding is read from the text of its statement or declaration, so a binding inside a
//! nested scope is read like a top-level one. A `node:` prefix is removed from every module name.

use super::names::{directory_of, resolve};
use super::syntax::spaced;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::regex::JavaRegex;

fn pattern(text: &str) -> JavaRegex {
    JavaRegex::new(text).expect("an import pattern")
}

static NAMED: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("import\\s*(?:type\\s*)?\\{([^}]*)}\\s*from\\s*['\"]([^'\"]+)['\"]"));
static DEFAULT: LazyLock<JavaRegex> = LazyLock::new(|| {
    pattern("import\\s*(?:type\\s*)?(\\w+)\\s*(?:,\\s*\\{[^}]*}\\s*)?from\\s*['\"]([^'\"]+)['\"]")
});
static NAMESPACE: LazyLock<JavaRegex> = LazyLock::new(|| {
    pattern("import\\s*(?:type\\s*)?\\*\\s*as\\s*(\\w+)\\s*from\\s*['\"]([^'\"]+)['\"]")
});
static REQUIRE: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("^(\\w+)\\s*=\\s*require\\s*\\(\\s*['\"]([^'\"]+)['\"]\\s*\\)"));
static REQUIRE_DESTRUCTURED: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("^\\{([^}]*)}\\s*=\\s*require\\s*\\(\\s*['\"]([^'\"]+)['\"]\\s*\\)"));
static TYPE_ONLY: LazyLock<JavaRegex> = LazyLock::new(|| pattern("^type\\s+"));

/// The imports of one file.
#[derive(Debug, Clone, Default)]
pub(super) struct NodeImports {
    named: HashMap<String, String>,
    modules: HashMap<String, String>,
    imported: HashMap<String, String>,
    project_locals: HashSet<String>,
    directory: String,
}

impl NodeImports {
    /// The imports of the file at `path`, whose tree is `root`.
    pub(super) fn of(root: &SyntaxNode, path: &str) -> Self {
        let mut imports = Self {
            directory: directory_of(path),
            ..Self::default()
        };
        imports.collect(root);
        imports
    }

    /// The `module.name` of a name imported from a module.
    pub(super) fn type_of(&self, local: &str) -> Option<&str> {
        self.named.get(local).map(String::as_str)
    }

    /// The module that an import or a `require()` binds a name to.
    pub(super) fn module_of(&self, local: &str) -> Option<&str> {
        self.modules.get(local).map(String::as_str)
    }

    /// The name that a call through a local name calls.
    pub(super) fn called_name(&self, local: &str) -> String {
        self.imported
            .get(local)
            .cloned()
            .unwrap_or_else(|| local.to_owned())
    }

    /// Whether a name is bound, as a whole module, to a file of the project.
    pub(super) fn is_project_module(&self, local: &str) -> bool {
        self.project_locals.contains(local)
    }

    fn collect(&mut self, node: &SyntaxNode) {
        if node.kind == "importStatement" {
            self.add_import(&spaced(node));
        } else if node.kind == "variableDeclaration" {
            self.add_require(&spaced(node));
        }
        for child in &node.children {
            self.collect(child);
        }
    }

    fn add_import(&mut self, text: &str) {
        if let Some(braces) = NAMED.captures(text) {
            let module = self.module(braces.text(2));
            self.bind_named(braces.text(1), &module, ",", " as ");
        }
        if let Some(defaults) = DEFAULT.captures(text) {
            self.bind_whole(defaults.text(1), defaults.text(2));
        }
        if let Some(namespace) = NAMESPACE.captures(text) {
            self.bind_whole(namespace.text(1), namespace.text(2));
        }
    }

    fn add_require(&mut self, text: &str) {
        if let Some(single) = REQUIRE.captures(text) {
            self.bind_whole(single.text(1), single.text(2));
            return;
        }
        if let Some(destructured) = REQUIRE_DESTRUCTURED.captures(text) {
            let module = self.module(destructured.text(2));
            self.bind_named(destructured.text(1), &module, ",", ":");
        }
    }

    fn bind_named(&mut self, specifiers: &str, module: &str, separator: &str, alias: &str) {
        for specifier in java_split(specifiers, separator) {
            let trimmed = specifier.trim();
            let bare = match TYPE_ONLY.find_all(trimmed).first() {
                Some(&(_, end)) => trimmed.chars().skip(end).collect(),
                None => trimmed.to_owned(),
            };
            let parts = java_split(&bare, alias);
            if parts.is_empty() {
                continue;
            }
            let name = parts[0].trim();
            let local = parts[parts.len() - 1].trim();
            if !name.is_empty() && !local.is_empty() {
                self.named
                    .insert(local.to_owned(), format!("{module}.{name}"));
                self.modules.insert(local.to_owned(), module.to_owned());
                self.imported.insert(local.to_owned(), name.to_owned());
            }
        }
    }

    fn bind_whole(&mut self, local: &str, specifier: &str) {
        let module = self.module(specifier);
        self.modules.insert(local.to_owned(), module);
        if specifier.starts_with('.') {
            self.project_locals.insert(local.to_owned());
        }
    }

    fn module(&self, specifier: &str) -> String {
        specifier
            .strip_prefix("node:")
            .map_or_else(|| resolve(&self.directory, specifier), str::to_owned)
    }
}

/// `text` split at each `separator` like `String#split`: trailing empty parts are dropped, and an
/// empty text is one empty part.
fn java_split<'a>(text: &'a str, separator: &str) -> Vec<&'a str> {
    if text.is_empty() {
        return vec![""];
    }
    let mut parts: Vec<&str> = text.split(separator).collect();
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    parts
}

/// The owner of the methods of an object that another file of the project exports: `module#object`
/// for `ns.object`, where `ns` is bound to a relative module as a whole.
pub(super) fn object_owner(imports: &NodeImports, written: &str) -> Option<String> {
    let dot = written.find('.')?;
    if written[dot + 1..].contains('.') {
        return None;
    }
    let local = &written[..dot];
    if !imports.is_project_module(local) {
        return None;
    }
    imports
        .module_of(local)
        .map(|module| format!("{module}#{}", &written[dot + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_drops_the_trailing_empty_parts() {
        assert_eq!(java_split("a,b,", ","), vec!["a", "b"]);
        assert_eq!(java_split("", ","), vec![""]);
        assert!(java_split(",", ",").is_empty());
        assert_eq!(java_split("x as ", " as "), vec!["x"]);
    }
}
