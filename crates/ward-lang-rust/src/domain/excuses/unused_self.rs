//! A method that ignores `self` and still has to take it: it stands in for another method of the same signature, or
//! it is the step of a builder that has nothing else to keep.
use super::{Place, at_places, function_name, place, takes_self};
use crate::domain::trees::{child, text};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

pub fn unused_self(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut methods = HashMap::new();
    count_methods(root, (0, 0), &mut methods);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let function = above.iter().rev().find(|one| one.kind == "function_");
        let module = above.iter().rev().find(|one| one.kind == "module").map_or((0, 0), |one| place(one));
        if node.kind == "selfParam" && function.is_some_and(|one| stands_in(one, module, &methods)) {
            excused.insert(place(node));
        }
    });
    excused
}

/// How many functions of each module of the file that take `self` have each name.
fn count_methods(node: &SyntaxNode, module: Place, found: &mut HashMap<(Place, String), usize>) {
    if node.kind == "function_"
        && takes_self(node)
        && let Some(name) = function_name(node)
    {
        *found.entry((module, name)).or_default() += 1;
    }
    let module = if node.kind == "module" { place(node) } else { module };
    node.children.iter().for_each(|below| count_methods(below, module, found));
}

/// A stub (nothing, `None`, a boolean or one of its parameters), one of two methods of one name (a variant for another
/// configuration, or the no-op twin of another type), or a builder step that returns a new `Self`.
fn stands_in(function: &SyntaxNode, module: Place, methods: &HashMap<(Place, String), usize>) -> bool {
    let twin = function_name(function)
        .is_some_and(|name| methods.get(&(module, name)).is_some_and(|count| *count > 1));
    let Some(body) = child(function, "blockExpression") else { return twin };
    let written = body.children.iter().filter(|one| !matches!(text(one).as_str(), "{" | "}") && !is_comment(one)).map(text).collect::<String>();
    twin || written.is_empty()
        || matches!(written.as_str(), "None" | "false" | "true")
        || parameters(function).contains(&written)
        || written.starts_with("Self{") && returns_self(function)
}

fn is_comment(node: &SyntaxNode) -> bool {
    node.kind == "comment"
}

fn parameters(function: &SyntaxNode) -> Vec<String> {
    fn collect(node: &SyntaxNode, found: &mut Vec<String>) {
        if node.kind == "functionParamPattern" {
            found.extend(child(node, "pattern").map(text));
        }
        node.children.iter().for_each(|below| collect(below, found));
    }
    let mut found = Vec::new();
    child(function, "functionParameters").into_iter().for_each(|all| collect(all, &mut found));
    found
}

fn returns_self(function: &SyntaxNode) -> bool {
    child(function, "functionReturnType").is_some_and(|ty| text(ty).ends_with("Self"))
}
