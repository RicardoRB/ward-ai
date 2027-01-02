//! A method of an anonymous class that overrides nothing and that nothing in the file calls.
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::jsyntax::name_of;
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, TypeMembers, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::rule::FactNeed;

const OBJECT: &str = "java.lang.Object";
const SHORTEST: usize = 2;
const SPECIAL: [&str; 2] = ["readResolve", "writeReplace"];
const HIDING: [&str; 2] = ["private", "abstract"];
const OBJECT_METHODS: [&str; 5] = ["toString/0", "hashCode/0", "equals/1", "clone/0", "finalize/0"];

/// What `uncallable-anonymous-method` reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&["creator", "createdName"], &[FactKind::Type, FactKind::Members])
}

/// The methods of anonymous class bodies that are dead code.
pub fn uncallable_anonymous_method() -> TypedFind {
    Box::new(|root, types| {
        let called = called_names(root);
        visits(root, &|kind| kind == "creator")
            .into_iter()
            .flat_map(|visit| dead_methods(visit.node, types, &called))
            .collect()
    })
}

fn dead_methods(creator: &SyntaxNode, types: &UnitTypeFacts, called: &BTreeSet<String>) -> Vec<Span> {
    let (Some(above), Some(body)) = (supertype(creator, types), class_body(creator)) else {
        return Vec::new();
    };
    let defined = signatures(&above);
    declared(body)
        .into_iter()
        .filter(|(method, modifiers)| dead(method, modifiers, &defined, called))
        .map(|(method, _)| method.span)
        .collect()
}

/// The name after the `::` of a method reference.
static METHOD_REFERENCE: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("::([A-Za-z_$][A-Za-z0-9_$]*)"));

fn called_names(root: &SyntaxNode) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = all_descendants(root)
        .into_iter()
        .filter(|node| node.kind == "methodCall")
        .map(|node| format!("{}/{}", name_of(node), argument_count(node)))
        .collect();
    out.extend(
        METHOD_REFERENCE
            .captures_all(&text(root))
            .iter()
            .map(|found| format!("{}/*", found.text(1))),
    );
    out
}

fn argument_count(call: &SyntaxNode) -> usize {
    all_descendants(call)
        .into_iter()
        .find(|node| node.kind == "arguments")
        .and_then(|args| kid(args, "expressionList"))
        .map_or(0, |list| list.children.iter().filter(|c| c.kind == "expression").count())
}

fn supertype(creator: &SyntaxNode, types: &UnitTypeFacts) -> Option<TypeMembers> {
    let name = kid(creator, "createdName")?;
    types.type_of(&name.span).filter(|ty| ty.name != OBJECT)?;
    types.members_of(&name.span).cloned()
}

fn class_body(creator: &SyntaxNode) -> Option<&SyntaxNode> {
    kid(kid(creator, "classCreatorRest")?, "classBody")
}

fn signatures(members: &TypeMembers) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = OBJECT_METHODS.iter().map(|s| (*s).to_owned()).collect();
    out.extend(
        members
            .methods
            .iter()
            .chain(members.inherited_methods.iter())
            .filter(|method| !method.is_static)
            .map(|method| format!("{}/{}", method.name, method.parameters.len())),
    );
    out
}

fn declared(body: &SyntaxNode) -> Vec<(&SyntaxNode, String)> {
    body.children
        .iter()
        .flat_map(|entry| {
            let modifiers: String = entry
                .children
                .iter()
                .filter(|part| part.kind == "modifier")
                .map(text)
                .collect::<String>()
                .to_lowercase();
            entry
                .children
                .iter()
                .filter(|part| part.kind == "memberDeclaration")
                .flat_map(|member| member.children.iter())
                .filter(|part| part.kind == "methodDeclaration")
                .map(move |method| (method, modifiers.clone()))
        })
        .collect()
}

fn arity(method: &SyntaxNode) -> usize {
    method
        .children
        .iter()
        .filter(|part| part.kind == "formalParameters")
        .flat_map(all_descendants)
        .filter(|node| node.kind == "formalParameter")
        .count()
}

fn dead(
    method: &SyntaxNode,
    modifiers: &str,
    defined: &BTreeSet<String>,
    called: &BTreeSet<String>,
) -> bool {
    let name = name_of(method);
    let arity = arity(method);
    let key = format!("{name}/{arity}");
    !special(&name, arity, modifiers)
        && !called.contains(&key)
        && !called.contains(&format!("{name}/*"))
        && (modifiers.contains("static") || !defined.contains(&key))
}

fn special(name: &str, arity: usize, modifiers: &str) -> bool {
    name.chars().count() < SHORTEST
        || name.contains('$')
        || (SPECIAL.contains(&name) && arity == 0)
        || modifiers.contains("inject")
        || modifiers.contains("@override")
        || HIDING.iter().any(|word| modifiers.contains(word))
}
