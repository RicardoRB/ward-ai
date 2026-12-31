//! A method that ignores `self` and still has to take it: it stands in for another method of the same signature, or
//! it is the step of a builder that has nothing else to keep.
use super::{Place, at_places, attributes, function_name, place, takes_self};
use crate::domain::trees::{child, text};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A method with `self` in a module of the file, by what decides whether another of its name can stand beside it.
struct Method {
    place: Place,
    of: String,
    conditional: bool,
    stub: bool,
}

type Methods = HashMap<(Place, String), Vec<Method>>;

pub fn unused_self(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut methods = Methods::new();
    collect(root, &mut Vec::new(), &mut methods);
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

fn collect<'a>(node: &'a SyntaxNode, above: &mut Vec<&'a SyntaxNode>, found: &mut Methods) {
    if node.kind == "function_"
        && takes_self(node)
        && let Some(name) = function_name(node)
    {
        let module = above.iter().rev().find(|one| one.kind == "module").map_or((0, 0), |one| place(one));
        let block = above.iter().rev().find(|one| matches!(one.kind.as_str(), "inherentImpl" | "traitImpl" | "trait_"));
        let of = block.and_then(|one| child(one, "type_").or_else(|| child(one, "identifier")));
        found.entry((module, name)).or_default().push(Method {
            place: place(node),
            of: of.map(text).unwrap_or_default(),
            conditional: above.iter().copied().chain([node]).any(|one| attributes(one).any(|name| name == "cfg")),
            stub: is_stub(node),
        });
    }
    above.push(node);
    node.children.iter().for_each(|below| collect(below, above, found));
    above.pop();
}

/// A stub, a method beside one of its name that is its variant under another configuration or a stub of it, or a
/// builder step that returns a new `Self`.
fn stands_in(function: &SyntaxNode, module: Place, methods: &Methods) -> bool {
    let own = place(function);
    let all = function_name(function).and_then(|name| methods.get(&(module, name)));
    let twin = all.is_some_and(|all| {
        let this = all.iter().find(|one| one.place == own);
        all.iter().filter(|other| other.place != own).any(|other| {
            other.stub || this.is_some_and(|this| this.of == other.of && (this.conditional || other.conditional))
        })
    });
    twin || is_stub(function) || body_of(function).is_some_and(|body| body.starts_with("Self{")) && returns_self(function)
}

fn body_of(function: &SyntaxNode) -> Option<String> {
    let body = child(function, "blockExpression")?;
    let inside = body.children.iter().filter(|one| !matches!(text(one).as_str(), "{" | "}") && !is_comment(one));
    Some(inside.map(text).collect())
}

/// Nothing, `None`, a boolean, `0` or one of its parameters.
fn is_stub(function: &SyntaxNode) -> bool {
    body_of(function).is_some_and(|written| {
        written.is_empty()
            || matches!(written.as_str(), "None" | "false" | "true" | "0")
            || parameters(function).contains(&written)
    })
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
