//! Where the names of a module come from, read from its imports: an imported name, a name bound
//! to a call of an imported class (`login = LoginManager()`), and the bases of a class once an
//! import has told what each stands for.
//!
//! shortcut: the reading is per file and ignores scopes, so a name bound to an imported call in
//! one function counts in the whole file; upgrade by reading the scope of each binding.

use crate::domain::syntax::ASSIGNMENT_PARTS;
use crate::domain::flow::{Aliases, import_aliases, resolve_import};
use crate::domain::syntax::{identifier, is_identifier, text, tokens};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The nodes of the target `self.name`: the owner, the dot and the attribute.
const SELF_ATTRIBUTE_PARTS: usize = 3;

/// Marks the bases of a class in the `detail` of its symbol; the names follow, separated by commas.
pub const BASES_PREFIX: &str = "bases:";
/// Marks an attribute of an object held by `self` that an absolute import supplies; the top-level
/// module follows.
pub const IMPORTED_PREFIX: &str = "imported:";

/// The absolute imports of a module, and the names it binds to a call of an imported callable.
pub struct Origins {
    imports: Aliases,
    built: BTreeMap<String, String>,
    held: BTreeMap<String, String>,
}

impl Origins {
    /// The origins of the names of the module `tree`.
    #[must_use]
    pub fn of(tree: &SyntaxNode) -> Self {
        let imports = import_aliases(tree, None);
        let mut built = BTreeMap::new();
        let mut held = BTreeMap::new();
        collect_built(tree, &imports, &mut built);
        collect_held(tree, &imports, &mut held);
        Self { imports, built, held }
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

    /// The top-level module that supplies the object stored in the attribute `name` of `self`, when
    /// the file assigns the attribute from a call of an imported callable (`self.conn =
    /// sqlite3.connect(path)`) or annotates it with an imported type (`conn: sqlite3.Connection`).
    #[must_use]
    pub fn module_held_by(&self, name: &str) -> Option<String> {
        let dotted = self.held.get(name)?;
        dotted.split('.').next().map(str::to_owned)
    }
}

/// Modules whose names an annotation uses without telling which library supplies the object.
const NEUTRAL_MODULES: [&str; 3] = ["typing", "typing_extensions", "collections"];

fn collect_held(node: &SyntaxNode, imports: &Aliases, held: &mut BTreeMap<String, String>) {
    if let Some((name, resolved)) = held_binding(node, imports) {
        held.entry(name).or_insert(resolved);
    }
    if node.kind == "funcdef" {
        collect_stored_parameters(node, &annotated_parameters(node, imports), held);
    }
    node.children
        .iter()
        .for_each(|child| collect_held(child, imports, held));
}

/// The parameters of `function` annotated with an imported type, with the type.
fn annotated_parameters(function: &SyntaxNode, imports: &Aliases) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut pending: Vec<&SyntaxNode> = function.children.iter().filter(|c| c.kind == "parameters").collect();
    while let Some(node) = pending.pop() {
        if let [name, colon, annotation, ..] = node.children.as_slice()
            && node.kind == "tfpdef"
            && text(colon) == ":"
            && let Some(resolved) = annotated_import(annotation, imports)
        {
            found.insert(identifier(name), resolved);
        }
        pending.extend(&node.children);
    }
    found
}

/// `self.name = parameter` holds an object of the parameter's type.
fn collect_stored_parameters(node: &SyntaxNode, types: &BTreeMap<String, String>, held: &mut BTreeMap<String, String>) {
    if node.kind == "expr_stmt"
        && node.children.len() == ASSIGNMENT_PARTS
        && text(&node.children[1]) == "="
        && let [owner, dot, name] = tokens(&node.children[0])[..]
        && let [value] = tokens(&node.children[2])[..]
        && text(owner) == "self"
        && text(dot) == "."
        && let Some(resolved) = types.get(text(value))
    {
        held.entry(text(name).to_owned()).or_insert_with(|| resolved.clone());
    }
    node.children
        .iter()
        .for_each(|child| collect_stored_parameters(child, types, held));
}

/// The attribute name and the imported dotted name of `self.name = callee(...)`,
/// `self.name: Type = ...` or a class-level `name: Type`.
fn held_binding(node: &SyntaxNode, imports: &Aliases) -> Option<(String, String)> {
    if node.kind != "expr_stmt" || node.children.len() < 2 {
        return None;
    }
    let target = tokens(&node.children[0]);
    let name = match target[..] {
        [name] => text(name),
        [owner, dot, name] if text(owner) == "self" && text(dot) == "." => text(name),
        _ => return None,
    };
    let operator = &node.children[1];
    let resolved = if operator.kind == "annassign" {
        operator.children.get(1).and_then(|annotation| annotated_import(annotation, imports))
    } else if text(operator) == "=" && target.len() == SELF_ATTRIBUTE_PARTS {
        let callee = callee_of(node.children.get(2)?)?;
        resolve_import(&callee, imports)
    } else {
        None
    };
    resolved.filter(|_| is_identifier(name)).map(|resolved| (name.to_owned(), resolved))
}

/// The first dotted name of an annotation that an import binds to a module other than `typing`.
fn annotated_import(annotation: &SyntaxNode, imports: &Aliases) -> Option<String> {
    let words: Vec<&str> = tokens(annotation).into_iter().flat_map(|token| annotation_words(text(token))).collect();
    let mut at = 0;
    while at < words.len() {
        if !is_identifier(words[at]) || words[at] == "None" {
            at += 1;
            continue;
        }
        let mut dotted = words[at].to_owned();
        at += 1;
        while at + 1 < words.len() && words[at] == "." && is_identifier(words[at + 1]) {
            dotted.push('.');
            dotted.push_str(words[at + 1]);
            at += 2;
        }
        let resolved = resolve_import(&dotted, imports)?;
        if !NEUTRAL_MODULES.contains(&resolved.split('.').next().unwrap_or_default()) {
            return Some(resolved);
        }
    }
    None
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
