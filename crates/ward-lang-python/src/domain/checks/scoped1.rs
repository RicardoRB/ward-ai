//! Checks over the scopes of a unit: unused imports and annotations, star imports, exports and
//! names that hide an outer one.
use super::helpers::of_kinds;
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
    parts.len() == 3 && text(&parts[1]) == "as" && text(&parts[0]) == text(&parts[2])
}

fn annotation_words(node: &SyntaxNode, words: &mut HashSet<String>) {
    match node.kind.as_str() {
        "tfpdef" => words_in_strings(node, words),
        "annassign" => {
            for part in &node.children {
                if text(part) == "=" {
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

/// Whether a line of the import statement that holds `place` ends in a `noqa` comment that covers F401.
fn marked_noqa(root: &SyntaxNode, unit: &SourceUnit, place: &Span) -> bool {
    let statement = of_kinds(root, &["import_name", "import_from"])
        .into_iter()
        .find(|visit| visit.node.span.start_offset() <= place.start_offset() && place.end_offset() <= visit.node.span.end_offset());
    let Some(statement) = statement else { return false };
    let lines: Vec<&str> = unit.text().lines().collect();
    (statement.node.span.start_line()..=statement.node.span.end_line())
        .filter_map(|line| lines.get(line - 1))
        .filter_map(|line| line.split_once('#').map(|(_, comment)| comment.trim().to_ascii_lowercase()))
        .any(|comment| comment.strip_prefix("noqa").is_some_and(|rest| rest.is_empty() || rest.starts_with(':') && rest.contains("f401")))
}

/// Whether `first` and `second` stand in different blocks of one `if` or `try`, so only one runs.
fn in_different_branches(root: &SyntaxNode, first: &Span, second: &Span) -> bool {
    // A block node has no extent of its own, so its first and last leaf bound it.
    let holds = |block: &SyntaxNode, span: &Span| {
        let words = leaves(block);
        words.first().zip(words.last()).is_some_and(|(head, tail)| {
            head.span.start_offset() <= span.start_offset() && span.end_offset() <= tail.span.end_offset()
        })
    };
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

/// Python imports whose bound name the file never uses and whose line carries no `noqa` for F401.
pub fn unused_import_binding(root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    let scopes = no_builtins(view);
    let kept = reexported(root);
    let mut found = Vec::new();
    for scope in scopes.scopes() {
        for binding in &scope.bindings {
            let unused = binding.kind == BindingKind::Import
                && !is_future(binding)
                && !kept.contains(&binding.name)
                && only_reads(&scopes, binding)
                && !alternative_in_use(root, &scopes, scope, binding);
            if unused && !submodule_follows(binding, scope) && !marked_noqa(root, unit, &binding.declaration) {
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

/// A local name of a function that hides a module-level name.
pub fn redefined_outer_name(_root: &SyntaxNode, view: &ScopeView) -> Vec<Hit> {
    let scopes = view.scopes();
    let outer: HashSet<&str> = scopes
        .module()
        .bindings
        .iter()
        .map(|binding| binding.name.as_str())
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
