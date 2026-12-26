//! Statements, handlers, comparisons and class bodies.
use super::bodies::{child, own, own_scope, parameter_names};
use super::helpers::{
    MethodSignature, ancestors, bare_name, binding_targets, canonical, decorated_with, has_bases,
    module_definitions, of_kinds,
};
use super::shapes::{blocks, matching_close, statements, top_level_arguments};
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{spaced_text, text};

/// The regular expression groups of `COMPARISON` that hold the left and the right operand.
const LEFT_GROUP: usize = 1;
const RIGHT_GROUP: usize = 3;

/// `pass` or `...` next to other statements of a block.
pub fn statement_list(ellipsis: bool) -> FindBoxed {
    let placeholder = if ellipsis { "..." } else { "pass" };
    Box::new(move |root, _| {
        let mut found = Vec::new();
        for visit in of_kinds(root, &["block"]) {
            let all = statements(visit.node);
            if all.len() > 1 {
                found.extend(
                    all.iter()
                        .filter(|s| text(s).trim() == placeholder)
                        .map(|s| Hit::at(s.span)),
                );
            }
        }
        found
    })
}

/// A `try` whose body holds more statements than `max`.
pub fn try_body_length(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        of_kinds(root, &["try_stmt"])
            .into_iter()
            .filter_map(|visit| {
                let body = *blocks(visit.node).first()?;
                let count = statements(body).len();
                (count > max).then(|| Hit::with(visit.node.span, count.to_string()))
            })
            .collect()
    })
}

static CALL_ITEM: Pattern = Pattern::new(|| java_pattern("^[\\w.]+\\(.*\\)$"));

fn binds(item: &SyntaxNode) -> bool {
    item.children.iter().any(|c| text(c) == "as")
}

/// A `with` that binds one item and leaves the next a bare expression that is not a call.
#[must_use]
pub fn confusing_with(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["with_stmt"]) {
        let items: Vec<&SyntaxNode> = visit
            .node
            .children
            .iter()
            .filter(|c| c.kind == "with_item")
            .collect();
        let confusing = items.windows(2).any(|pair| {
            binds(pair[0]) && !binds(pair[1]) && !CALL_ITEM.is_whole_match(&text(pair[1]))
        });
        if confusing {
            found.push(Hit::at(visit.node.span));
        }
    }
    found
}

/// The same import statement twice at module level, or `import package` after `import package.sub`.
#[must_use]
pub fn reimported(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    const WRAPPERS: [&str; 7] = [
        "file_input",
        "stmt",
        "compound_stmt",
        "simple_stmts",
        "simple_stmt",
        "small_stmt",
        "import_stmt",
    ];
    let mut seen = HashSet::new();
    let mut bound_by_submodule = HashSet::new();
    let mut found = Vec::new();
    for visit in of_kinds(root, &["import_name", "import_from"]) {
        let top = visit
            .ancestors
            .iter()
            .all(|a| WRAPPERS.contains(&a.kind.as_str()));
        if !top {
            continue;
        }
        let statement = text(visit.node);
        let repeated = !seen.insert(statement);
        // `import pkg.sub` already binds `pkg`, so a later `import pkg` adds nothing.
        let package = plain_import(visit.node);
        let implied = package.is_some_and(|name| bound_by_submodule.contains(&name));
        if let Some(name) = submodule_import(visit.node) {
            bound_by_submodule.insert(name);
        }
        if repeated || implied {
            found.push(Hit::with(visit.node.span, spaced_text(visit.node).replace(" . ", ".")));
        }
    }
    found
}

/// The dotted name of an `import` of one module with no alias, read from the syntax tree: the
/// text of a statement drops the spaces, so `import a.b as c` would read as the module `a.bas c`.
fn single_import(statement: &SyntaxNode) -> Option<String> {
    let [_, names] = statement.children.as_slice() else {
        return None;
    };
    let [only] = names.children.as_slice() else {
        return None;
    };
    let [dotted] = only.children.as_slice() else {
        return None;
    };
    (statement.kind == "import_name").then(|| text(dotted))
}

/// The module of `import module`, a single name with no alias.
fn plain_import(statement: &SyntaxNode) -> Option<String> {
    single_import(statement).filter(|name| !name.contains('.'))
}

/// The package that `import package.sub` binds, a dotted name with no alias.
fn submodule_import(statement: &SyntaxNode) -> Option<String> {
    let name = single_import(statement)?;
    name.split_once('.').map(|(package, _)| package.to_owned())
}

static METHOD_NAME: Pattern = Pattern::new(|| java_pattern("^def(\\w+)"));

/// A class with more public methods than `max`.
pub fn too_many_public_methods(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        of_kinds(root, &["classdef"])
            .into_iter()
            .filter_map(|visit| {
                // A property's getter and setter share one public name.
                let count = own(visit.node, &["funcdef"], &["funcdef", "classdef"])
                    .into_iter()
                    .filter_map(|m| {
                        METHOD_NAME
                            .captures(&text(m))
                            .map(|name| name.text(1).to_owned())
                            .filter(|name| !name.starts_with('_'))
                    })
                    .collect::<std::collections::BTreeSet<_>>()
                    .len();
                (count > max).then(|| Hit::with(visit.node.span, count.to_string()))
            })
            .collect()
    })
}

static EXCEPT_TUPLE: Pattern =
    Pattern::new(|| java_pattern("^except\\(([A-Za-z_][\\w]*(?:,[\\w]+)+)\\)"));

fn overlaps(names: &[String]) -> bool {
    let canonicals: Vec<String> = names.iter().map(|n| canonical(n)).collect();
    let none = BTreeMap::new();
    canonicals.iter().enumerate().any(|(index, name)| {
        let above: BTreeSet<String> = ancestors(name, &none);
        canonicals.iter().enumerate().any(|(other, candidate)| {
            other != index && (above.contains(candidate) || (other < index && name == candidate))
        })
    })
}

/// `except (A, B)` where one exception is a subclass of the other, or the same.
#[must_use]
pub fn overlapping_except(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["except_clause"])
        .into_iter()
        .filter(|visit| {
            EXCEPT_TUPLE
                .captures(&text(visit.node))
                .is_some_and(|tuple| {
                    let names: Vec<String> = tuple.text(1).split(',').map(str::to_owned).collect();
                    overlaps(&names)
                })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// `raise X` where `X` is a module-level class without bases.
#[must_use]
pub fn raise_non_exception(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let plain: HashSet<String> = module_definitions(root)
        .into_iter()
        .filter(|(_, d)| d.kind == "classdef" && !has_bases(d))
        .map(|(name, _)| name)
        .collect();
    of_kinds(root, &["raise_stmt"])
        .into_iter()
        .filter(|visit| {
            let parts = &visit.node.children;
            parts.len() >= 2 && {
                let operand = text(&parts[1]);
                plain.contains(operand.split('(').next().unwrap_or_default())
            }
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn targets_argument(loop_node: &SyntaxNode, arguments: &BTreeSet<String>) -> bool {
    child(loop_node, "exprlist")
        .map(|targets| super::bodies::names(&text(targets)))
        .is_some_and(|names| names.iter().any(|n| arguments.contains(n)))
}

/// A `for` target or `except ... as` name that reuses a parameter name.
#[must_use]
pub fn redefined_argument_from_local(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let arguments = parameter_names(visit.node);
        for each in own_scope(visit.node, &["for_stmt"]) {
            if targets_argument(each, &arguments) {
                found.push(Hit::at(each.span));
            }
        }
        for handler in own_scope(visit.node, &["except_clause"]) {
            let bound = handler
                .children
                .iter()
                .rfind(|c| c.kind == "name")
                .map(text);
            if bound.is_some_and(|name| arguments.contains(&name)) {
                found.push(Hit::at(handler.span));
            }
        }
    }
    found
}

static LITERAL_FORMAT: Pattern =
    Pattern::new(|| java_pattern("^(\"[^\"]*\"|'[^']*')\\.format\\(.*"));
static PLAIN_NAME: Pattern = Pattern::new(|| java_pattern("^\\w+$"));

fn repeats_name(source: &str) -> bool {
    let Some(at) = source.find(".format(") else {
        return false;
    };
    let open = at + ".format".len();
    let Some(close) = matching_close(source, open) else {
        return false;
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    top_level_arguments(&source[open + 1..close])
        .into_iter()
        .any(|argument| {
            PLAIN_NAME.is_whole_match(&argument) && {
                let seen = counts.entry(argument).or_default();
                *seen += 1;
                *seen > 1
            }
        })
}

/// `"...".format(x, x)` with a name repeated.
#[must_use]
pub fn duplicate_format_argument(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            let source = text(visit.node);
            LITERAL_FORMAT.is_whole_match(&source) && repeats_name(&source)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn operators(comparison: &SyntaxNode) -> Vec<String> {
    comparison
        .children
        .iter()
        .filter(|c| c.kind == "comp_op")
        .map(text)
        .collect()
}

fn mixes_groups(operators: &[String]) -> bool {
    const VALUE: [&str; 6] = ["<", "<=", ">", ">=", "!=", "=="];
    const IDENTITY: [&str; 2] = ["is", "isnot"];
    const MEMBERSHIP: [&str; 2] = ["in", "notin"];
    let first = operators[0].as_str();
    let group: &[&str] = if VALUE.contains(&first) {
        &VALUE
    } else if IDENTITY.contains(&first) {
        &IDENTITY
    } else {
        &MEMBERSHIP
    };
    !operators.iter().all(|op| group.contains(&op.as_str()))
}

/// A comparison chain that mixes value, identity and membership operators.
#[must_use]
pub fn mixed_comparison_chain(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["comparison"])
        .into_iter()
        .filter(|visit| {
            let ops = operators(visit.node);
            ops.len() > 1 && mixes_groups(&ops)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

static COMPARISON: Pattern = Pattern::new(|| java_pattern("^([\\w.]+)(==|!=|<=|>=|<|>)([\\w.]+)$"));

/// A comparison of a function with something else, where the function is never called.
#[must_use]
pub fn callable_comparison(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let definitions = module_definitions(root);
    let bare = |operand: &str| {
        definitions
            .get(operand)
            .is_some_and(|d| d.kind == "funcdef" && own_scope(d, &["raise_stmt"]).is_empty())
    };
    of_kinds(root, &["comparison"])
        .into_iter()
        .filter(|visit| {
            COMPARISON
                .whole_captures(&text(visit.node))
                .is_some_and(|c| usize::from(bare(c.text(LEFT_GROUP))) + usize::from(bare(c.text(RIGHT_GROUP))) == 1)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn instance_or_class_method(ancestors_of: &[&SyntaxNode]) -> bool {
    ancestors_of
        .iter()
        .rev()
        .find(|a| ["funcdef", "classdef", "lambdef"].contains(&a.kind.as_str()))
        .is_some_and(|scope| {
            scope.kind == "classdef" && !decorated_with(ancestors_of, "staticmethod")
        })
}

/// An assignment to `self` or `cls` inside a method.
#[must_use]
pub fn self_cls_assignment(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        if !instance_or_class_method(&visit.ancestors) {
            continue;
        }
        let Some(signature) = MethodSignature::of(visit.node).filter(|s| !s.positional.is_empty())
        else {
            continue;
        };
        let first = &signature.positional[0].name;
        for statement in own_scope(visit.node, &["expr_stmt"]) {
            for target in binding_targets(statement) {
                if bare_name(target).as_ref() == Some(first) {
                    found.push(Hit::at(target.span));
                }
            }
        }
    }
    found
}

static CAPTURE_NAME: Pattern = Pattern::new(|| java_pattern("^[A-Za-z_]\\w*$"));

fn capture_pattern(case: &SyntaxNode) -> Option<&SyntaxNode> {
    if case.children.iter().any(|c| c.kind == "guard") {
        return None;
    }
    let pattern = case
        .children
        .iter()
        .find(|c| text(c) != "case" && text(c) != ":" && c.kind != "block")?;
    let name = text(pattern);
    (CAPTURE_NAME.is_whole_match(&name) && !matches!(name.as_str(), "_" | "True" | "False" | "None")).then_some(pattern)
}

/// A capture pattern in a `match` case that is not the last one, which catches everything.
#[must_use]
pub fn bare_capture_pattern(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["match_stmt"]) {
        let cases: Vec<&SyntaxNode> = visit
            .node
            .children
            .iter()
            .filter(|c| c.kind == "case_block")
            .collect();
        let earlier = &cases[..cases.len().saturating_sub(1)];
        found.extend(
            earlier
                .iter()
                .filter_map(|case| capture_pattern(case))
                .map(|p| Hit::at(p.span)),
        );
    }
    found
}

/// A call whose own arguments put a `*args` unpacking after a keyword argument.
#[must_use]
pub fn star_after_keyword(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["arglist"])
        .into_iter()
        .filter(|visit| {
            let mut keyword_seen = false;
            visit
                .node
                .children
                .iter()
                .filter(|c| c.kind == "argument")
                .any(|argument| {
                    let first = argument.children.first().map(text);
                    let keyword = argument.children.get(1).is_some_and(|c| text(c) == "=");
                    let star = first.as_deref() == Some("*") && argument.children.len() == 2;
                    let reported = star && keyword_seen;
                    keyword_seen |= keyword;
                    reported
                })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
