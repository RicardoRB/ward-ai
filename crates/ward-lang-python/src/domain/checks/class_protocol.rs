//! Classes used against the protocol they claim: context managers, iterators, enums, metaclasses.
use super::class_index::{Info, classes, enclosing_class, enum_member_names};
use super::helpers::of_kinds;
use super::shapes::class_name_of;
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

static WITH_CALL: Pattern = Pattern::new(|| java_pattern("^with\\s*(\\w+)\\("));
static ASYNC_WITH_CALL: Pattern = Pattern::new(|| java_pattern("^async\\s*with\\s*(\\w+)\\("));
static METACLASS: Pattern = Pattern::new(|| java_pattern("metaclass=(\\w+)"));
static BAD_METACLASS: Pattern = Pattern::new(|| java_pattern("\\d.*|None|True|False"));

type Classes<'t> = BTreeMap<String, Info<'t>>;

fn with_calls(
    root: &SyntaxNode,
    call: &Pattern,
    (enter, exit): (&str, &str),
    known: &Classes<'_>,
) -> Vec<Hit> {
    of_kinds(root, &["with_stmt", "async_stmt"])
        .into_iter()
        .filter(|visit| !under_async(visit))
        .filter(|visit| {
            call.captures(&text(visit.node))
                .and_then(|named| known.get(named.text(1)))
                .is_some_and(|info| {
                    info.bases.is_empty()
                        && !(info.members.contains(enter) && info.members.contains(exit))
                })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// Whether the node is the `with` statement of an `async with`, which the async protocol governs.
fn under_async(visit: &Visit<'_>) -> bool {
    visit.node.kind == "with_stmt"
        && visit
            .ancestors
            .last()
            .is_some_and(|parent| parent.kind == "async_stmt")
}

fn non_iterators(root: &SyntaxNode, known: &Classes<'_>) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|visit| {
            let source = text(visit.node);
            known
                .get(&enclosing_class(&visit.ancestors))
                .is_some_and(|info| {
                    source.starts_with("def__iter__")
                        && !info.members.contains("__next__")
                        && source.contains("returnself")
                        && !source.contains("returnself.")
                })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn enum_with_members(base: &str, known: &Classes<'_>, assigners: &BTreeSet<&str>) -> bool {
    known.get(base).is_some_and(|parent| {
        parent.bases.iter().any(|name| name.ends_with("Enum")) && assigners.contains(base)
    })
}

fn enum_extensions(root: &SyntaxNode, known: &Classes<'_>) -> Vec<Hit> {
    let assigners: BTreeSet<&str> = known
        .keys()
        .map(String::as_str)
        .filter(|name| !enum_member_names(root, name).is_empty())
        .collect();
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter(|visit| {
            known
                .get(&class_name_of(&text(visit.node)))
                .is_some_and(|info| {
                    info.bases
                        .iter()
                        .any(|base| enum_with_members(base, known, &assigners))
                })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn invalid_metaclasses(root: &SyntaxNode, known: &Classes<'_>) -> Vec<Hit> {
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter(|visit| {
            METACLASS.captures(&text(visit.node)).is_some_and(|meta| {
                let name = meta.text(1);
                BAD_METACLASS.is_whole_match(name)
                    || known.get(name).is_some_and(|info| info.bases.is_empty())
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn eq_without_hash(known: &Classes<'_>) -> Vec<Hit> {
    known
        .values()
        .filter(|info| info.members.contains("__eq__") && !info.text.contains("__hash__"))
        .map(|info| Hit::at(info.node.span))
        .collect()
}

/// A class used against the protocol `problem` names, or `None` when the problem is unknown.
pub fn class_protocol(problem: &str) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    let known_problem = [
        "not-context-manager",
        "not-async-context-manager",
        "non-iterator-returned",
        "invalid-enum-extension",
        "invalid-metaclass",
        "eq-without-hash",
    ]
    .contains(&problem.as_str());
    known_problem.then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| {
            let known = classes(root);
            match problem.as_str() {
                "not-context-manager" => {
                    with_calls(root, &WITH_CALL, ("__enter__", "__exit__"), &known)
                }
                "not-async-context-manager" => {
                    with_calls(root, &ASYNC_WITH_CALL, ("__aenter__", "__aexit__"), &known)
                }
                "non-iterator-returned" => non_iterators(root, &known),
                "invalid-enum-extension" => enum_extensions(root, &known),
                "invalid-metaclass" => invalid_metaclasses(root, &known),
                _ => eq_without_hash(&known),
            }
        }) as FindBoxed
    })
}
