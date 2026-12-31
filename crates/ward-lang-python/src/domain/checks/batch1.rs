//! Small structural checks: loops, imports, globals, handlers and literals.
use super::private_imports::bound_names;
use super::scope_names::deleted_names;
use super::bodies::{assigned_names, child, own, own_scope};
use super::shapes::{blocks, has_keyword, nearest_scope_class, sole_if, top_level_arguments};
use super::support::{Hit, Pattern, java_pattern};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text, visits};

/// The regular expression group that holds the written index.
const INDEX_GROUP: usize = 4;

fn of_kinds<'t>(
    root: &'t SyntaxNode,
    kinds: &[&str],
) -> Vec<ward_analysis_engine::domain::check::Visit<'t>> {
    visits(root, &|kind| kinds.contains(&kind))
}

static STOP_ITERATION: Pattern = Pattern::new(|| java_pattern("^raiseStopIteration(?!\\w)"));

/// `raise StopIteration` inside a generator.
#[must_use]
pub fn stop_iteration_return(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        if own_scope(visit.node, &["yield_expr", "yield_stmt"]).is_empty() {
            continue;
        }
        for raise in own_scope(visit.node, &["raise_stmt"]) {
            if STOP_ITERATION.is_match(&text(raise)) {
                found.push(Hit::at(raise.span));
            }
        }
    }
    found
}

/// A loop with an `else` and no `break`.
#[must_use]
pub fn useless_else_on_loop(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["for_stmt", "while_stmt"])
        .into_iter()
        .filter(|visit| {
            let has_else = visit
                .node
                .children
                .iter()
                .any(|c| c.children.is_empty() && text(c) == "else");
            has_else && !breaks_out_of(visit.node)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// A `break` that leaves `lp`: in its body, or in the `else` of a loop nested in that body.
fn breaks_out_of(lp: &SyntaxNode) -> bool {
    let body_end = lp.children.iter().position(|c| c.children.is_empty() && text(c) == "else");
    lp.children[..body_end.unwrap_or(lp.children.len())].iter().any(breaks_through)
}

fn breaks_through(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "break_stmt" => true,
        "funcdef" | "classdef" => false,
        "for_stmt" | "while_stmt" => {
            let else_at = node.children.iter().position(|c| c.children.is_empty() && text(c) == "else");
            else_at.is_some_and(|at| node.children[at..].iter().any(breaks_through))
        }
        _ => node.children.iter().any(breaks_through),
    }
}

static SELF_ASSIGNMENT: Pattern = Pattern::new(|| java_pattern("^([A-Za-z_][\\w.]*)\\s*=\\s*\\1$"));

/// `x = x` outside a class body.
#[must_use]
pub fn self_assigning_variable(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|visit| {
            SELF_ASSIGNMENT.is_whole_match(&text(visit.node))
                && nearest_scope_class(&visit.ancestors).is_empty()
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn plain_if(node: &SyntaxNode) -> bool {
    !has_keyword(node, "elif") && !has_keyword(node, "else")
}

/// An `if` whose only statement is another `if`, neither with `elif` or `else`.
#[must_use]
pub fn collapsible_if(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .filter(|visit| {
            plain_if(visit.node)
                && blocks(visit.node)
                    .first()
                    .and_then(|block| sole_if(block))
                    .is_some_and(plain_if)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// The names that an import or a `del` of the function binds or unbinds.
fn rebound_names(function: &SyntaxNode) -> impl Iterator<Item = String> {
    let imported = own_scope(function, &["import_name", "import_from"]).into_iter().flat_map(bound_names);
    let deleted = own_scope(function, &["del_stmt"]).into_iter().flat_map(deleted_names);
    imported.chain(deleted)
}

/// A `global` statement naming something the function never assigns.
#[must_use]
pub fn global_variable_not_assigned(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let mut assigned = assigned_names(visit.node);
        assigned.extend(rebound_names(visit.node));
        for global in own_scope(visit.node, &["global_stmt"]) {
            let unassigned = global
                .children
                .iter()
                .filter(|c| c.kind == "name")
                .any(|name| !assigned.contains(&text(name)));
            if unassigned {
                found.push(Hit::at(global.span));
            }
        }
    }
    found
}

/// A bare `except` followed by another handler.
#[must_use]
pub fn except_order(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["try_stmt"]) {
        let mut bare = None;
        for c in &visit.node.children {
            if c.kind != "except_clause" {
                continue;
            }
            if let Some(span) = bare {
                found.push(Hit::at(span));
                break;
            }
            if text(c) == "except" {
                bare = Some(c.span);
            }
        }
    }
    found
}

static FSTRING: Pattern = Pattern::new(|| java_pattern("^[rRbBuU]{0,2}[fF][rRbBuU]?[\"'].*"));

/// A docstring written as an f-string.
#[must_use]
pub fn fstring_docstring(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef", "classdef"])
        .into_iter()
        .filter_map(|visit| {
            let block = child(visit.node, "block")?;
            let first = leaves(block)
                .into_iter()
                .find(|leaf| !text(leaf).trim().is_empty())?;
            FSTRING
                .is_whole_match(&text(first))
                .then(|| Hit::at(first.span))
        })
        .collect()
}

const MAX_BEFORE_STAR: usize = 1 << 8;

/// An assignment target with too many names before a starred one.
#[must_use]
pub fn star_unpack_limit(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|visit| {
            let statement = visit.node;
            statement.children.iter().any(|c| text(c) == "=")
                && too_many_before_star(&text(&statement.children[0]))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn too_many_before_star(target: &str) -> bool {
    top_level_arguments(target)
        .iter()
        .position(|part| part.starts_with('*'))
        .is_some_and(|index| index > MAX_BEFORE_STAR)
}

fn module_of(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let stem = path.strip_suffix(".py").unwrap_or(path).replace('/', ".");
    stem.strip_suffix(".__init__").unwrap_or(&stem).to_owned()
}

/// A module that imports itself.
#[must_use]
pub fn import_self(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let module = module_of(unit.path());
    let path = unit.path();
    let init = path.ends_with("/__init__.py") || path == "__init__.py";
    if module.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for visit in of_kinds(root, &["import_name", "import_from"]) {
        // `from pkg import sub` in `pkg/__init__.py` loads a submodule, not the package itself.
        if init && visit.node.kind == "import_from" {
            continue;
        }
        for name in own(visit.node, &["dotted_name"], &[]) {
            if text(name) == module {
                found.push(Hit::at(name.span));
            }
        }
    }
    found
}

static SUBSCRIPT: Pattern =
    Pattern::new(|| java_pattern("^(\\[|\\()([^\\[\\](){}*]*)(\\]|\\))\\[(-?\\d+)\\]$"));

/// An index that is outside a literal sequence.
#[must_use]
pub fn index_range(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| out_of_range(&text(visit.node)))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn out_of_range(source: &str) -> bool {
    let Some(found) = SUBSCRIPT.whole_captures(source.trim()) else {
        return false;
    };
    let inside = found.text(2);
    if found.text(1) != "[" && !inside.trim().is_empty() && !inside.contains(',') {
        return false;
    }
    let length = i64::try_from(super::shapes::elements(inside).len()).unwrap_or(i64::MAX);
    found
        .text(INDEX_GROUP)
        .parse::<i64>()
        .is_ok_and(|index| index >= length || index < -length)
}
