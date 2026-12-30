//! Checks over the scopes of a unit: unused imports and annotations, star imports, exports and
//! names that hide an outer one.
use crate::domain::syntax::BINARY_PARTS;
use super::file_comments::comments;
use super::type_comment::is_type_comment;
use super::extents::{Extent, extent, type_checking_blocks, within};
use super::helpers::{decorator_names, of_kinds};
use super::support::Hit;
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{
    Binding, BindingFlag, BindingKind, ReferenceAccess, Scope, ScopeKind, UnitScopes,
};
use ward_analysis_engine::domain::check::{ScopeView, UnusedBindings, leaves, text, visits};

fn no_builtins(view: &ScopeView) -> UnitScopes {
    view.scopes_in(&BTreeSet::new())
}

fn only_reads(scopes: &UnitScopes, binding: &Binding) -> bool {
    scopes
        .uses_of(binding)
        .iter()
        .all(|usage| usage.access == ReferenceAccess::Write)
}

fn by_start(mut hits: Vec<Hit>) -> Vec<Hit> {
    hits.sort_by_key(|hit| hit.span.start_offset());
    hits
}

// ---- unused-import-binding ----

fn words_in_strings(node: &SyntaxNode, words: &mut HashSet<String>) {
    for leaf in leaves(node) {
        let token = text(leaf);
        if token.contains(['\'', '"']) {
            let mut word = String::new();
            for ch in token.chars().chain(std::iter::once(' ')) {
                if ch.is_alphanumeric() || ch == '_' {
                    word.push(ch);
                } else {
                    if word.chars().next().is_some_and(|f| !f.is_ascii_digit()) {
                        words.insert(std::mem::take(&mut word));
                    }
                    word.clear();
                }
            }
        }
    }
}

fn is_redundant_alias(node: &SyntaxNode) -> bool {
    if node.kind != "import_as_name" && node.kind != "dotted_as_name" {
        return false;
    }
    let parts = &node.children;
    parts.len() == BINARY_PARTS && text(&parts[1]) == "as" && text(&parts[0]) == text(&parts[2])
}

fn annotation_words(node: &SyntaxNode, words: &mut HashSet<String>) {
    match node.kind.as_str() {
        "tfpdef" | "typeparam" => words_in_strings(node, words),
        "annassign" => {
            // the value of a type alias is a type, so a name quoted there is read too
            let alias = node.children.get(1).is_some_and(|a| text(a).rsplit('.').next() == Some("TypeAlias"));
            for part in &node.children {
                if text(part) == "=" && !alias {
                    break;
                }
                words_in_strings(part, words);
            }
        }
        "funcdef" => {
            let parts = &node.children;
            for (index, part) in parts.iter().enumerate().take(parts.len().saturating_sub(1)) {
                if text(part) == "->" {
                    words_in_strings(&parts[index + 1], words);
                }
            }
        }
        _ => {}
    }
}

fn reexported(root: &SyntaxNode) -> HashSet<String> {
    let mut names = HashSet::new();
    for visit in visits(root, &|_| true) {
        let node = visit.node;
        if node.kind == "expr_stmt" && text(node).starts_with("__all__") {
            words_in_strings(node, &mut names);
        }
        if is_redundant_alias(node) {
            names.insert(text(&node.children[2]));
        }
        annotation_words(node, &mut names);
    }
    names
}

fn is_future(binding: &Binding) -> bool {
    binding
        .origin
        .as_ref()
        .is_some_and(|origin| origin.specifier == "__future__")
}

fn submodule_follows(binding: &Binding, scope: &Scope) -> bool {
    scope.bindings.iter().any(|other| {
        other.kind == BindingKind::Import
            && other != binding
            && other.declaration.start_offset() > binding.declaration.start_offset()
            && other.name == binding.name
            && other
                .origin
                .as_ref()
                .is_some_and(|origin| origin.specifier.starts_with(&format!("{}.", binding.name)))
    })
}

/// An `import pkg.sub` that a later `import pkg` of the same scope follows: reads of `pkg` meet the
/// later binding, which `reimported` reports as the duplicate, so the first import is not unused.
fn plain_import_follows(binding: &Binding, scope: &Scope) -> bool {
    binding.origin.as_ref().is_some_and(|own| own.specifier.starts_with(&format!("{}.", binding.name)))
        && scope.bindings.iter().any(|other| {
            other.kind == BindingKind::Import
                && other != binding
                && other.declaration.start_offset() > binding.declaration.start_offset()
                && other.name == binding.name
                && other.origin.as_ref().is_some_and(|origin| origin.specifier == binding.name)
        })
}

/// Whether `first` and `second` stand in different blocks of one `if` or `try`, so only one runs.
fn in_different_branches(root: &SyntaxNode, first: &Span, second: &Span) -> bool {
    // A block node has no extent of its own, so its first and last leaf bound it.
    let holds = |block: &SyntaxNode, span: &Span| extent(block).is_some_and(|e| within(span, &[e]));

    visits(root, &|kind| matches!(kind, "if_stmt" | "try_stmt"))
        .iter()
        .any(|visit| {
            let blocks = || visit.node.children.iter().filter(|c| c.kind == "block");
            blocks().any(|b| holds(b, first)) && blocks().any(|b| holds(b, second) && !holds(b, first))
        })
}

/// A binding of the same name in another branch of the same statement that the file reads.
fn alternative_in_use(root: &SyntaxNode, scopes: &UnitScopes, scope: &Scope, binding: &Binding) -> bool {
    scope.bindings.iter().any(|other| {
        other != binding
            && other.name == binding.name
            && !only_reads(scopes, other)
            && in_different_branches(root, &binding.declaration, &other.declaration)
    })
}

/// A local variable that nothing reads, unless another branch of the same `if` or `try` binds the
/// name again and the file reads that one.
pub fn unused_local_variable(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = view.scopes();
    let found = scopes
        .scopes()
        .iter()
        .filter(|scope| UnusedBindings::is_local_scope(scope) && !scope.open)
        .flat_map(|scope| scope.bindings.iter().map(move |binding| (scope, binding)))
        .filter(|(scope, binding)| {
            UnusedBindings::is_unused(binding, scopes) && !alternative_in_use(root, scopes, scope, binding)
        })
        .map(|(_, binding)| Hit::with(binding.declaration, binding.name.clone()))
        .collect();
    by_start(found)
}

/// The bodies of a `try` that an `except ImportError` answers: the import there is the check
/// that a package is installed, not a use of it.
fn import_probes(root: &SyntaxNode) -> Vec<Extent> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .filter(|visit| {
            visit.node.children.iter().any(|c| {
                c.kind == "except_clause" && ["ImportError", "ModuleNotFoundError"].iter().any(|name| text(c).contains(name))
            })
        })
        .filter_map(|visit| visit.node.children.iter().find(|c| c.kind == "block").and_then(extent))
        .collect()
}

/// A package `__init__.py` gathers the names of its modules, and a `wsgi.py` or `asgi.py` hands its
/// `app` to the server; neither is read inside the file.
fn read_outside(unit: &SourceUnit, name: &str) -> bool {
    match unit.path().rsplit('/').next() {
        Some("__init__.py") => true,
        Some("wsgi.py" | "asgi.py") => matches!(name, "app" | "application"),
        _ => false,
    }
}

/// The names that the `# type:` comments write, with the line of each.
fn type_comment_words(root: &SyntaxNode, unit: &SourceUnit) -> Vec<(usize, String)> {
    comments(root, unit)
        .iter()
        .filter_map(|comment| Some((comment.line, comment.body().strip_prefix("type:")?.trim())))
        .map(|(line, written)| (line, written.split('#').next().unwrap_or_default().trim()))
        // prose after `type:` names nothing
        .filter(|(_, written)| !written.starts_with("ignore") && is_type_comment(written))
        .flat_map(|(line, written)| {
            written.split(|c: char| !c.is_alphanumeric() && c != '_').map(move |word| (line, word.to_owned()))
        })
        .collect()
}

/// Python imports whose bound name the file never uses. A `noqa` for F401 is a project suppression
/// the gate lists and `honor-suppressions` turns off, not a part of this rule.
pub fn unused_import_binding(root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    let scopes = no_builtins(view);
    let kept = reexported(root);
    let (probes, checking) = (import_probes(root), type_checking_blocks(root));
    let mut quoted = HashSet::new();
    words_in_strings(root, &mut quoted);
    let typed = type_comment_words(root, unit);
    let mut found = Vec::new();
    for scope in scopes.scopes() {
        for binding in &scope.bindings {
            let unused = binding.kind == BindingKind::Import
                && !is_future(binding)
                && !read_outside(unit, &binding.name)
                && !within(&binding.declaration, &probes)
                && !(within(&binding.declaration, &checking) && quoted.contains(&binding.name))
                && !kept.contains(&binding.name)
                && !typed.iter().any(|(line, word)| {
                    *word == binding.name && (scope.span.start_line()..=scope.span.end_line()).contains(line)
                })
                && only_reads(&scopes, binding)
                && !alternative_in_use(root, &scopes, scope, binding);
            if unused && !submodule_follows(binding, scope) && !plain_import_follows(binding, scope) {
                found.push(Hit::with(binding.declaration, binding.name.clone()));
            }
        }
    }
    by_start(found)
}

// ---- star-import-usage ----

/// Names that no scope declares inside a scope a star import leaves open.
pub fn star_import_usage(_root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = no_builtins(view);
    scopes
        .unresolved()
        .into_iter()
        .filter(|reference| scopes.is_open(reference))
        .map(|reference| Hit::with(reference.span, reference.name.clone()))
        .collect()
}

// ---- unused-annotation ----

fn annotation_only(statement: &SyntaxNode) -> bool {
    let parts = &statement.children;
    parts.len() == 2
        && parts[1].kind == "annassign"
        && leaves(&parts[1]).iter().all(|leaf| text(leaf) != "=")
}

fn declared_in(binding: &Binding, target: &Span) -> bool {
    target.start_offset() <= binding.declaration.start_offset()
        && binding.declaration.end_offset() <= target.end_offset()
}

fn local_unused(scopes: &UnitScopes, binding: &Binding) -> bool {
    let in_function = scopes
        .scopes()
        .iter()
        .any(|scope| scope.id == binding.scope && scope.kind == ScopeKind::Function);
    in_function && only_reads(scopes, binding)
}

/// A local name that a function annotates without a value and never reads.
pub fn unused_annotation(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = no_builtins(view);
    let all = scopes.bindings();
    let mut found = Vec::new();
    for visit in of_kinds(root, &["expr_stmt"]) {
        if !annotation_only(visit.node) {
            continue;
        }
        let target = visit.node.children[0].span;
        if let Some(binding) = all
            .iter()
            .find(|binding| declared_in(binding, &target) && local_unused(&scopes, binding))
        {
            found.push(Hit::with(target, binding.name.clone()));
        }
    }
    found
}

// ---- undefined-export ----

fn is_export_assignment(statement: &SyntaxNode) -> bool {
    visits(statement, &|kind| kind == "expr_stmt")
        .iter()
        .any(|visit| text(visit.node).starts_with("__all__="))
}

fn is_quoted(token: &str) -> bool {
    let mut chars = token.chars();
    let first = chars.next();
    let last = token.chars().last();
    token.chars().count() >= 2
        && first.is_some_and(|c| c == '"' || c == '\'')
        && last.is_some_and(|c| c == '"' || c == '\'')
}

fn unquoted(token: &str) -> String {
    let start = token.strip_prefix(['"', '\'']).unwrap_or(token);
    start.strip_suffix(['"', '\'']).unwrap_or(start).to_owned()
}

/// Names `__all__` lists that the module does not bind.
pub fn undefined_export(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = no_builtins(view);
    let bound: HashSet<&str> = scopes
        .module()
        .bindings
        .iter()
        .map(|binding| binding.name.as_str())
        .collect();
    // PEP 562: a module `__getattr__` can supply any name.
    if scopes.module().open || bound.contains("__getattr__") {
        return Vec::new();
    }
    let mut found = Vec::new();
    for statement in root.children.iter().filter(|s| is_export_assignment(s)) {
        for leaf in leaves(statement) {
            let token = text(leaf);
            let name = unquoted(&token);
            if is_quoted(&token) && !bound.contains(name.as_str()) {
                found.push(Hit::with(leaf.span, name));
            }
        }
    }
    found
}

// ---- redefined-outer-name ----

fn hides(binding: &Binding, outer: &HashSet<&str>) -> bool {
    matches!(
        binding.kind,
        BindingKind::Variable | BindingKind::Parameter | BindingKind::Constant
    ) && outer.contains(binding.name.as_str())
        && !binding.has(BindingFlag::Global)
        && !binding.has(BindingFlag::Nonlocal)
}

/// The functions of the module that a decorator makes a pytest fixture: a test names the fixture it
/// asks for by a parameter of the same name, so that parameter is no accident.
fn fixture_names(root: &SyntaxNode) -> HashSet<String> {
    of_kinds(root, &["decorated"])
        .into_iter()
        .filter(|visit| decorator_names(visit.node).iter().any(|name| name.rsplit('.').next() == Some("fixture")))
        .filter_map(|visit| {
            let function = visit.node.children.iter().find(|child| child.kind == "funcdef")?;
            function.children.iter().find(|c| c.kind == "name" || c.kind == "NAME").map(text)
        })
        .collect()
}

/// The start offsets of the names that `except ... as name` binds: Python deletes such a name when
/// its handler ends, so it is not a module-level name a function can hide.
fn handler_names(root: &SyntaxNode) -> HashSet<usize> {
    of_kinds(root, &["except_clause"])
        .into_iter()
        .filter_map(|visit| {
            let parts = visit.node.children.as_slice();
            let after = parts.iter().position(|part| text(part) == "as")? + 1;
            parts.get(after).map(|name| name.span.start_offset())
        })
        .collect()
}

/// A local name of a function that hides a module-level name.
pub fn redefined_outer_name(root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = view.scopes();
    let fixtures = fixture_names(root);
    let handlers = handler_names(root);
    let outer: HashSet<&str> = scopes
        .module()
        .bindings
        .iter()
        .filter(|binding| !handlers.contains(&binding.declaration.start_offset()))
        .map(|binding| binding.name.as_str())
        .filter(|name| !fixtures.contains(*name))
        .collect();
    let found = scopes
        .scopes()
        .iter()
        .filter(|scope| scope.kind == ScopeKind::Function)
        .flat_map(|scope| scope.bindings.iter())
        .filter(|binding| hides(binding, &outer))
        .map(|binding| Hit::with(binding.declaration, binding.name.clone()))
        .collect();
    by_start(found)
}

// ---- outside-scope ----

fn contains(outer: &Span, inner: &Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// Nodes of `kinds` that no scope of a kind in `within` encloses.
pub fn outside_scope(
    root: &SyntaxNode,
    view: &ScopeView,
    kinds: &BTreeSet<String>,
    within: &[ScopeKind],
) -> Vec<Hit> {
    let enclosing: Vec<Span> = view
        .scopes()
        .scopes()
        .iter()
        .filter(|scope| within.contains(&scope.kind))
        .map(|scope| scope.span)
        .collect();
    visits(root, &|kind| kinds.contains(kind))
        .into_iter()
        .map(|visit| visit.node.span)
        .filter(|span| enclosing.iter().all(|outer| !contains(outer, span)))
        .map(Hit::at)
        .collect()
}
