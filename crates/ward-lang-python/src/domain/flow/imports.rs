//! What a file imports, and what its names stand for.

use super::super::syntax::{children, dotted_name, identifier, is_identifier, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Maps each name an import binds to the dotted name it stands for.
pub type Aliases = HashMap<String, String>;

/// The imports of a file; a relative import is skipped when `path` is `None`.
#[must_use]
pub fn of(tree: &SyntaxNode, path: Option<&str>) -> Aliases {
    let mut aliases = Aliases::new();
    collect(tree, &mut aliases, path);
    aliases
}

fn collect(node: &SyntaxNode, aliases: &mut Aliases, path: Option<&str>) {
    match node.kind.as_str() {
        "import_name" => import_name(node, aliases),
        "import_from" => import_from(node, aliases, path),
        kind if holds_no_statement(kind) => {}
        _ => {
            for child in &node.children {
                collect(child, aliases, path);
            }
        }
    }
}

/// The kinds of expressions and their parts, below which no import can stand.
fn holds_no_statement(kind: &str) -> bool {
    matches!(
        kind,
        "expr_stmt" | "testlist_star_expr" | "testlist_comp" | "testlist" | "exprlist" | "test" | "or_test"
            | "and_test" | "not_test" | "comparison" | "expr" | "atom_expr" | "atom" | "trailer" | "arglist"
            | "argument" | "namedexpr_test" | "parameters" | "decorators" | "with_item" | "except_clause"
    )
}

fn import_name(statement: &SyntaxNode, aliases: &mut Aliases) {
    for names in children(statement, "dotted_as_names") {
        for alias in children(names, "dotted_as_name") {
            let Some(dotted) = children(alias, "dotted_name").first().copied() else {
                continue;
            };
            let module = dotted_name(dotted);
            match children(alias, "name").first() {
                None => {
                    aliases.insert(root(&module).to_owned(), root(&module).to_owned());
                }
                Some(bound) => {
                    aliases.insert(identifier(bound), module);
                }
            }
        }
    }
}

fn import_from(statement: &SyntaxNode, aliases: &mut Aliases, path: Option<&str>) {
    let written = from_module(statement);
    let resolved = if written.starts_with('.') && path.is_none() {
        None
    } else {
        absolute(&written, path.unwrap_or(""))
    };
    let Some(module) = resolved else {
        return;
    };
    for names in children(statement, "import_as_names") {
        for alias in children(names, "import_as_name") {
            let parts = children(alias, "name");
            let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
                continue;
            };
            let member = identifier(first);
            let value = if module.is_empty() {
                member
            } else {
                format!("{module}.{member}")
            };
            aliases.insert(identifier(last), value);
        }
    }
}

fn from_module(statement: &SyntaxNode) -> String {
    let mut module = String::new();
    for child in &statement.children {
        let word = text(child);
        if word.starts_with('.') {
            module.push_str(word);
        } else if child.kind == "dotted_name" {
            module.push_str(&dotted_name(child));
        } else if word == "import" {
            break;
        }
    }
    module
}

fn root(dotted: &str) -> &str {
    dotted.split('.').next().unwrap_or(dotted)
}

/// The absolute module a written (possibly relative) module name stands for in the file at `path`.
#[must_use]
pub fn absolute(written: &str, path: &str) -> Option<String> {
    let level = written.chars().take_while(|c| *c == '.').count();
    if level == 0 {
        return (!written.is_empty()).then(|| written.to_owned());
    }
    let directory = directory(path);
    let climb = level - 1;
    if climb > directory.len() {
        return None;
    }
    let base = directory[..directory.len() - climb].join(".");
    let rest = &written[level..];
    Some(if base.is_empty() || rest.is_empty() {
        format!("{base}{rest}")
    } else {
        format!("{base}.{rest}")
    })
}

fn directory(path: &str) -> Vec<&str> {
    path.rfind('/').map_or_else(Vec::new, |slash| {
        path[..slash]
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect()
    })
}

/// The dotted module name of the file at `path`, when every segment is an identifier.
#[must_use]
pub fn module_name(path: &str) -> Option<String> {
    let relative = path.strip_suffix(".py")?;
    let package = relative == "__init__" || relative.ends_with("/__init__");
    let dotted = if package {
        relative.rfind('/').map_or("", |slash| &relative[..slash])
    } else {
        relative
    };
    let valid = !dotted.is_empty() && dotted.split('/').all(is_identifier);
    valid.then(|| dotted.replace('/', "."))
}
