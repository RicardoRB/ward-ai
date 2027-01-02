//! The finders that read the shape of one class: the order of its members, the size of an
//! interface, overloads of one name, and a class that only holds data.
use super::{Options, child, function_name, has_modifier, has_token};
use crate::domain::checks::kotlin::source_tokens::overload_name;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The member kinds of a class body, in the order they should come: properties and initializers,
/// secondary constructors, functions, then the companion object.
const ORDER: [&[&str]; 4] = [
    &["propertyDeclaration", "anonymousInitializer"],
    &["secondaryConstructor"],
    &["functionDeclaration"],
    &["companionObject"],
];
/// The modifiers that keep a class from being a plain data holder.
const NOT_PLAIN: [&str; 8] = ["open", "abstract", "sealed", "data", "inner", "enum", "annotation", "value"];

fn members(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    body.children
        .iter()
        .filter(|m| m.kind == "classMemberDeclaration")
        .filter_map(|m| m.children.first())
        .collect()
}

fn rank(member: &SyntaxNode) -> Option<usize> {
    ORDER.iter().position(|kinds| kinds.contains(&member.kind.as_str()))
}

/// A member that comes before one of a later group in the order of properties, initializers,
/// secondary constructors, functions and the companion object.
#[must_use]
pub fn class_ordering(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "classBody") {
        let mut highest = 0;
        for member in members(visit.node) {
            let Some(own) = rank(member) else { continue };
            if own < highest {
                found.push(RuleMatch::at(member.span, options.say("")));
            }
            highest = highest.max(own);
        }
    }
    found
}

/// An interface that declares more than `max` functions and properties.
#[must_use]
pub fn complex_interface(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "classDeclaration")
        .into_iter()
        .filter(|visit| has_token(visit.node, "interface"))
        // The members of an `actual` or `external` interface are fixed by its `expect` or the host.
        .filter(|visit| !has_modifier(visit.node, "actual") && !has_modifier(visit.node, "external"))
        .filter_map(|visit| {
            let count = child(visit.node, "classBody").map_or(0, |body| {
                members(body).iter().filter(|m| matches!(m.kind.as_str(), "functionDeclaration" | "propertyDeclaration")).count()
            });
            (count > options.max).then(|| RuleMatch::at(visit.node.span, options.say(&count.to_string())))
        })
        .collect()
}

/// The function that makes the number of overloads of one name on one receiver type, in a class or a
/// file, pass `max`.
#[must_use]
pub fn method_overloading(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    let mut scopes: Vec<Vec<&SyntaxNode>> = vec![root
        .children
        .iter()
        .filter(|c| c.kind == "topLevelObject")
        .filter_map(|c| c.children.first())
        .collect()];
    scopes.extend(visits(root, &|kind| kind == "classBody").into_iter().map(|v| members(v.node)));
    for scope in scopes {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        // An override keeps the name its supertype fixes, so it is no choice of this class.
        for function in scope.into_iter().filter(|m| m.kind == "functionDeclaration" && !has_modifier(m, "override")) {
            let count = seen.entry(overload_name(function)).or_insert(0);
            *count += 1;
            if *count == options.max + 1 {
                found.push(RuleMatch::at(function.span, options.say(&function_name(function))));
            }
        }
    }
    found
}

/// A final class without supertypes whose only members are the properties of its primary
/// constructor and plain properties, which a data class gives with `equals`, `hashCode` and `copy`.
#[must_use]
pub fn use_data_class(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "classDeclaration")
        .into_iter()
        .map(|visit| visit.node)
        .filter(|class| has_token(class, "class") && child(class, "delegationSpecifiers").is_none())
        .filter(|class| !NOT_PLAIN.iter().any(|word| has_modifier(class, word)) && !annotated(class))
        .filter(|class| holds_properties(class) && only_properties(class))
        .map(|class| RuleMatch::at(class.span, options.say("")))
        .collect()
}

fn holds_properties(class: &SyntaxNode) -> bool {
    child(class, "primaryConstructor")
        .and_then(|constructor| child(constructor, "classParameters"))
        .is_some_and(|list| {
            let parameters: Vec<_> = list.children.iter().filter(|c| c.kind == "classParameter").collect();
            !parameters.is_empty() && parameters.iter().all(|p| has_token(p, "val") || has_token(p, "var"))
        })
}

fn only_properties(class: &SyntaxNode) -> bool {
    child(class, "classBody").is_none_or(|body| members(body).iter().all(|m| m.kind == "propertyDeclaration" && is_plain_property(m)))
}

/// A `val` with a value of its own: no `var`, `lateinit`, delegate or accessor, which `equals` and
/// `copy` of a data class would leave out of what the object is.
fn is_plain_property(property: &SyntaxNode) -> bool {
    has_token(property, "val")
        && !has_token(property, "by")
        && !has_modifier(property, "lateinit")
        && child(property, "getter").is_none()
        && child(property, "setter").is_none()
}

/// Whether a framework may rely on the class through an annotation, as an entity or a serializable.
fn annotated(class: &SyntaxNode) -> bool {
    child(class, "modifierList").is_some_and(|list| child(list, "annotations").is_some())
}
