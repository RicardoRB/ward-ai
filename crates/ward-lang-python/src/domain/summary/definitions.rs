//! What the unused-definition rules need from a module: the top-level functions and classes it
//! declares, and the identifiers it uses.
//!
//! shortcut: a name is used when any file spells it, with no scope or import resolution, so a
//! same-named local variable hides a dead definition; upgrade by resolving imports per file.
//! Decorated definitions are left out because decorators register them (routes, fixtures, entry
//! points). Like vulture, a `getattr` or `hasattr` string literal uses the attribute it names, and
//! importing `unittest`, `mock` or `django` uses the names of their whitelists.

use super::members;
use crate::domain::exports::{declared_all, top_level_statements};
use crate::domain::fstring::is_f_string;
use crate::domain::syntax::{children, dotted_name, is_identifier, text, tokens};
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Symbol, SyntaxNode};

const GETATTR_MIN_ARGUMENTS: usize = 2;
const GETATTR_MAX_ARGUMENTS: usize = 3;
const HASATTR_ARGUMENTS: usize = 2;
const NAME_ARGUMENT: usize = 1;
const APP_CONFIG: &str = "AppConfig";
const MIN_QUOTED: usize = 2;

// vulture's bundled whitelists for unittest and unittest.mock, which it applies when the module is
// imported.
const UNITTEST_WHITELIST: [&str; 11] = [
    "setUp",
    "tearDown",
    "setUpClass",
    "tearDownClass",
    "run",
    "skipTest",
    "debug",
    "failureException",
    "longMessage",
    "maxDiff",
    "subTest",
];
// Hooks that Django calls by name: forms, model fields, admin classes, management commands, URL
// converters and authentication backends. A name of this set is used when the module uses Django.
const DJANGO_WHITELIST: [&str; 20] = [
    "clean",
    "lookups",
    "queryset",
    "get_user",
    "authenticate",
    "add_arguments",
    "handle",
    "to_python",
    "to_url",
    "model_post_init",
    "get_queryset",
    "save_model",
    "get_urls",
    "has_add_permission",
    "has_change_permission",
    "has_delete_permission",
    "has_view_permission",
    "is_staff",
    "is_superuser",
    "is_active",
];
const MOCK_WHITELIST: [&str; 2] = ["return_value", "side_effect"];
const HTML_PARSER_HOOKS: [&str; 9] = [
    "handle_starttag",
    "handle_endtag",
    "handle_startendtag",
    "handle_data",
    "handle_comment",
    "handle_entityref",
    "handle_charref",
    "handle_decl",
    "handle_pi",
];
// Hooks that a library reads or calls by name, used when the module uses the library.
const LIBRARY_HOOKS: [(&str, &[&str]); 5] = [
    ("configparser", &["optionxform"]),
    ("marshmallow", &["_deserialize", "_serialize"]),
    ("StatsClientBase", &["_send", "pipeline", "close"]),
    ("alembic", &["upgrade", "downgrade"]),
    ("HTMLParser", &HTML_PARSER_HOOKS),
];

// A string that names a class or function by its dotted path, as a Django setting does.
static DOTTED_PATH: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"^["'][A-Za-z_][A-Za-z0-9_]*(?:[.:][A-Za-z_][A-Za-z0-9_]*)+["']$"#).ok());
static WORD: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").ok());

/// The undecorated top-level functions and classes of the module `tree`, then the methods,
/// properties and attributes of the module.
#[must_use]
pub fn declared(tree: &SyntaxNode) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    for statement in top_level_statements(tree) {
        let kind = match statement.kind.as_str() {
            "funcdef" => "function",
            "classdef" => "class",
            _ => continue,
        };
        // Django finds the AppConfig of an installed app by convention, so no name spells it.
        if is_app_config(statement) {
            continue;
        }
        if let Some(name) = children(statement, "name").into_iter().next() {
            symbols.push(Symbol {
                name: dotted_name(name),
                span: statement.span,
                kind: kind.to_owned(),
                detail: String::new(),
            });
        }
    }
    symbols.extend(members::declared(tree));
    symbols
}

/// Whether `statement` is a class with `AppConfig` among its bases.
fn is_app_config(statement: &SyntaxNode) -> bool {
    statement.kind == "classdef"
        && children(statement, "arglist")
            .into_iter()
            .flat_map(tokens)
            .any(|token| text(token) == APP_CONFIG)
}

/// Every identifier under `tree` except the name a `def` or `class` introduces and the name an
/// assignment stores on a target, plus the entries of a literal `__all__`, which export a name
/// without using it, and the whitelisted names of an imported unittest or mock.
#[must_use]
pub fn used_names(tree: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    collect(tree, &mut names, None);
    if let Some(listed) = declared_all(tree) {
        names.extend(listed);
    }
    add_whitelist(&mut names, "unittest", &UNITTEST_WHITELIST);
    add_whitelist(&mut names, "mock", &MOCK_WHITELIST);
    add_whitelist(&mut names, "django", &DJANGO_WHITELIST);
    for (library, hooks) in LIBRARY_HOOKS {
        add_whitelist(&mut names, library, hooks);
    }
    names
}

fn add_whitelist(names: &mut BTreeSet<String>, library: &str, hooks: &[&str]) {
    if names.contains(library) {
        names.extend(hooks.iter().map(|hook| (*hook).to_owned()));
    }
}

/// Adds the names under `node`, leaving out `skip`, the stored name of an assignment.
fn collect(node: &SyntaxNode, names: &mut BTreeSet<String>, skip: Option<&SyntaxNode>) {
    if node.kind == "comment" || skip == Some(node) {
        return;
    }
    if node.children.is_empty() {
        add_leaf_names(text(node), names);
        return;
    }
    add_attribute_literal(node, names);
    let stored = members::stored_attribute(node).or(skip);
    let mut skipped = node.kind != "funcdef" && node.kind != "classdef";
    for child in &node.children {
        if !skipped && child.kind == "name" {
            skipped = true;
        } else {
            collect(child, names, stored);
        }
    }
}

/// The identifier of a leaf, or every word of an f-string, attribute names included.
fn add_leaf_names(word: &str, names: &mut BTreeSet<String>) {
    if is_identifier(word) {
        names.insert(word.to_owned());
    } else if DOTTED_PATH.as_ref().is_some_and(|dotted| dotted.is_match(word)) {
        // "app.backends.EmailBackend" or "package.module:factory" names the target by its last part.
        let inner = &word[..word.len() - 1];
        names.insert(inner[inner.rfind(['.', ':']).map_or(0, |dot| dot + 1)..].to_owned());
    } else if let Some(name) = quoted_reference(word) {
        names.insert(name.to_owned());
    } else if is_f_string(word) {
        // Every word counts, so {self.port} uses the attribute port.
        if let Some(pattern) = WORD.as_ref() {
            names.extend(pattern.find_iter(word).map(|found| found.as_str().to_owned()));
        }
    }
}

/// The name of a string that is only a name or a call of one, `"factory"` or `'factory("a", 1)'`,
/// which a loader by name (an app factory, a dispatch table) resolves to the definition.
fn quoted_reference(word: &str) -> Option<&str> {
    let quote = word.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let inner = word.strip_prefix(quote)?.strip_suffix(quote)?;
    let name = inner.split('(').next()?;
    (is_identifier(name) && (name.len() == inner.len() || inner.ends_with(')'))).then_some(name)
}

/// The attribute that `getattr(x, "name")` or `hasattr(x, "name")` names.
fn add_attribute_literal(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    // The call's arguments follow the callee, and a call may be followed by more trailers.
    if node.kind != "atom_expr" || node.children.len() < 2 {
        return;
    }
    let trailer = &node.children[1];
    let callee = dotted_name(&node.children[0]);
    if trailer.kind != "trailer" || (callee != "getattr" && callee != "hasattr") {
        return;
    }
    let arguments: Vec<&SyntaxNode> = children(trailer, "arglist")
        .into_iter()
        .flat_map(|list| children(list, "argument"))
        .collect();
    let valid = if callee == "getattr" {
        (GETATTR_MIN_ARGUMENTS..=GETATTR_MAX_ARGUMENTS).contains(&arguments.len())
    } else {
        arguments.len() == HASATTR_ARGUMENTS
    };
    let name = valid
        .then(|| string_literal(arguments[NAME_ARGUMENT]))
        .flatten()
        .filter(|name| is_identifier(name));
    names.extend(name);
}

/// The contents of `argument` when it is one plain quoted string.
fn string_literal(argument: &SyntaxNode) -> Option<String> {
    let [token] = tokens(argument)[..] else {
        return None;
    };
    let word = text(token);
    let quote = word.chars().next()?;
    let quoted = word.len() >= MIN_QUOTED
        && (quote == '\'' || quote == '"')
        && word.ends_with(quote);
    quoted.then(|| word[1..word.len() - 1].to_owned())
}
