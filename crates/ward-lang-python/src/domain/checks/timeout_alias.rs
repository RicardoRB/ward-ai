//! `socket.timeout` and `asyncio.TimeoutError` caught or raised where the built-in `TimeoutError`
//! is the same class. It is so only from a Python version on, so each finding carries the version
//! and is reported for a project whose oldest supported Python has it.
use super::helpers::{of_kinds, unwrap_any};
use super::name_table::{Bind, NameTable};
use super::statement_readers::{call_arguments, imports};
use super::support::Hit;
use crate::domain::flow::import_aliases;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text};

const BUILTIN: &str = "TimeoutError";
/// Each alias with the version from which it is the built-in class, as major * 100 + minor.
const ALIASES: [(&str, u32, &str); 3] = [
    ("socket.timeout", 310, "3.10"),
    ("asyncio.TimeoutError", 311, "3.11"),
    ("asyncio.exceptions.TimeoutError", 311, "3.11"),
];
type Alias = (&'static str, u32, &'static str);

/// The `except` clauses and `raise` statements that name an alias of the built-in `TimeoutError`.
#[must_use]
pub fn timeout_error_alias(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    if !imports(root, "socket") && !imports(root, "asyncio") {
        return Vec::new();
    }
    let candidates: Vec<(Visit<'_>, Vec<String>)> = of_kinds(root, &["except_clause", "raise_stmt"])
        .into_iter()
        .map(|visit| {
            let named = named_classes(visit.node);
            (visit, named)
        })
        .filter(|(_, named)| !named.is_empty())
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let table = NameTable::of(root);
    candidates.iter().filter_map(|(visit, named)| finding(&table, visit, named)).collect()
}

/// The dotted names of the classes a clause catches or a statement raises.
fn named_classes(node: &SyntaxNode) -> Vec<String> {
    if node.kind == "raise_stmt" {
        return node.children.get(1).and_then(|raised| dotted(raised, true)).into_iter().collect();
    }
    // `except`, then `*` for a group, then the classes.
    let Some(caught) = node.children.iter().skip(1).find(|c| text(c) != "*") else {
        return Vec::new();
    };
    let inner = unwrap_any(caught);
    match inner.children.as_slice() {
        [open, list, _] if inner.kind == "atom" && text(open) == "(" => {
            list.children.iter().filter_map(|item| dotted(item, false)).chain(dotted(list, false)).collect()
        }
        _ => dotted(inner, false).into_iter().collect(),
    }
}

/// `a.b.c` of an expression that is only that, or, when `callable`, a call of it.
fn dotted(expression: &SyntaxNode, callable: bool) -> Option<String> {
    let node = unwrap_any(expression);
    if node.kind == "NAME" {
        return Some(text(node));
    }
    let (head, trailers) = node.children.split_first().filter(|_| node.kind == "atom_expr")?;
    let mut name = text(head);
    let attributes = trailers.iter().take_while(|t| t.children.first().is_some_and(|dot| text(dot) == ".")).count();
    trailers[..attributes].iter().for_each(|trailer| name.push_str(&text(trailer)));
    let rest = &trailers[attributes..];
    let whole = rest.is_empty() || (callable && rest.len() == 1 && call_arguments(&rest[0]).is_some());
    whole.then_some(name)
}

/// The alias that a dotted name stands for where `scope` reads it: every binding of its head must
/// be an import, and each must lead to the same alias.
fn alias_of(table: &NameTable<'_>, scope: usize, name: &str) -> Option<Alias> {
    let (head, rest) = name.find('.').map_or((name, ""), |at| name.split_at(at));
    let mut found: Option<Alias> = None;
    for bind in table.lookup(scope, head)? {
        let Bind::Import(statement) = bind else {
            return None;
        };
        let target = format!("{}{rest}", import_aliases(statement, None).get(head)?);
        let alias = *ALIASES.iter().find(|alias| alias.0 == target)?;
        if found.is_some_and(|earlier| earlier.1 != alias.1) {
            return None;
        }
        found = Some(alias);
    }
    found
}

/// One finding for a clause, about the alias that the oldest Python makes the built-in.
fn finding(table: &NameTable<'_>, visit: &Visit<'_>, named: &[String]) -> Option<Hit> {
    let scope = table.scope_at(&visit.ancestors);
    let (written, (full, version, since)) = named
        .iter()
        .filter_map(|name| Some((name, alias_of(table, scope, name)?)))
        .min_by_key(|(_, alias)| alias.1)?;
    let fact = format!("{full} is an alias of the built-in {BUILTIN} since Python {since}");
    if written == BUILTIN {
        // The import itself replaces the built-in name, so the advice is to drop it.
        let message = format!("{fact}; drop the import and use the built-in {BUILTIN}");
        return Some(Hit::with(visit.node.span, message).needing_target(version));
    }
    // "Use TimeoutError" must name the built-in, or the class an import puts in its place.
    let needed = if table.is_builtin(scope, BUILTIN) {
        version
    } else {
        version.max(alias_of(table, scope, BUILTIN)?.1)
    };
    Some(Hit::with(visit.node.span, format!("{fact}; use {BUILTIN}")).needing_target(needed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;
    use ward_frontend::infrastructure::python::PythonFrontend;

    /// The version and message of each finding of the source.
    fn found(source: &str) -> Vec<(u32, String)> {
        let tree = PythonFrontend::shape_text(source).expect("parses");
        let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, source).expect("unit");
        timeout_error_alias(&tree, &unit).into_iter().map(|hit| (hit.target_needed, hit.value)).collect()
    }

    fn versions(source: &str) -> Vec<u32> {
        found(source).into_iter().map(|(version, _)| version).collect()
    }

    #[test]
    fn each_alias_needs_the_version_that_made_it_the_built_in_class() {
        let source = "import socket\nimport asyncio as aio\nfrom asyncio.exceptions import TimeoutError as Slow\ntry:\n    pass\nexcept socket.timeout:\n    pass\nexcept aio.TimeoutError:\n    pass\nexcept Slow:\n    pass\n";
        assert_eq!(versions(source), [310, 311, 311]);
    }

    #[test]
    fn a_clause_with_both_aliases_reports_the_one_the_older_python_has() {
        let source = "import socket, asyncio\ntry:\n    pass\nexcept (asyncio.TimeoutError, socket.timeout):\n    pass\n";
        let findings = found(source);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0], (310, "socket.timeout is an alias of the built-in TimeoutError since Python 3.10; use TimeoutError".to_owned()));
    }

    #[test]
    fn an_imported_built_in_name_is_advised_to_be_dropped() {
        let source = "from asyncio import TimeoutError\ntry:\n    pass\nexcept TimeoutError:\n    pass\n";
        assert_eq!(found(source), [(311, "asyncio.TimeoutError is an alias of the built-in TimeoutError since Python 3.11; drop the import and use the built-in TimeoutError".to_owned())]);
    }

    #[test]
    fn the_advice_needs_the_name_to_be_the_built_in_class() {
        let replaced = "import socket\nfrom asyncio import TimeoutError\nraise socket.timeout()\n";
        assert_eq!(versions(replaced), [311]);
        let own = "import socket\nclass TimeoutError(Exception):\n    pass\nraise socket.timeout()\n";
        assert_eq!(versions(own), Vec::<u32>::new());
    }
}
