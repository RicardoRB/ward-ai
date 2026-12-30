//! Trait derives and trait impls of one type that stand in one scope: a derive that a hand-written impl of a related
//! trait contradicts, and the inherent constructors that a missing `Default` impl leaves bare.
use super::Found;
use crate::domain::trees::{child, children, find, leaves, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// What one scope says about its types.
struct Facts<'a> {
    /// The types the scope defines and the traits each one derives.
    types: Vec<(String, Vec<String>, &'a SyntaxNode)>,
    /// The `impl` blocks that name a trait, with the trait and the type each one implements it for.
    traits: Vec<TraitImpl<'a>>,
    /// The inherent `impl` blocks of a type without generic parameters.
    inherent: Vec<(String, &'a SyntaxNode)>,
    /// Every item of the scope.
    items: Vec<&'a SyntaxNode>,
}

struct TraitImpl<'a> {
    item: &'a SyntaxNode,
    block: &'a SyntaxNode,
    name: String,
    on: String,
    generic: bool,
}

impl Facts<'_> {
    fn derives(&self, on: &str, name: &str) -> bool {
        self.types.iter().any(|(t, derived, _)| t == on && derived.iter().any(|d| d == name))
    }

    fn implements(&self, on: &str, name: &str) -> bool {
        self.traits.iter().any(|t| t.on == on && t.name == name)
    }

    fn has(&self, on: &str, name: &str) -> bool {
        self.derives(on, name) || self.implements(on, name)
    }

    /// Whether the scope defines `on` with a `#[must_use]` attribute.
    fn must_use_type(&self, on: &str) -> bool {
        self.types
            .iter()
            .any(|(t, _, item)| t == on && children(item, "outerAttribute").any(|a| text(a).starts_with("#[must_use")))
    }

    fn defines(&self, on: &str) -> bool {
        self.types.iter().any(|(t, _, _)| t == on)
    }
}

type Scan = fn(&Facts) -> Vec<Found>;

pub(super) fn derived_hash_with_manual_eq(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| manual(facts, "PartialEq", |on| facts.derives(on, "Hash")))
}

pub(super) fn copy_iterator(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| manual(facts, "Iterator", |on| facts.has(on, "Copy")))
}

pub(super) fn unsafe_derive_deserialize(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| {
        let unsafe_impl = |on: &str| {
            let inherent = facts.inherent.iter().any(|(t, block)| t == on && has_unsafe(block));
            inherent || facts.traits.iter().any(|t| t.on == on && has_unsafe(t.block))
        };
        facts
            .types
            .iter()
            .filter(|(on, derived, _)| derived.iter().any(|d| d == "Deserialize") && unsafe_impl(on))
            .map(|(_, _, item)| Found::sure(item.span))
            .collect()
    })
}

/// Whether an unsafe block or an unsafe method sits in `block`.
fn has_unsafe(block: &SyntaxNode) -> bool {
    find(block, "unsafeBlockExpression").is_some()
        || children(block, "associatedItem")
            .filter_map(function)
            .any(|f| child(f, "functionQualifiers").is_some_and(|q| text(q).contains("unsafe")))
}

pub(super) fn derive_ord_xor_partial_ord(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| {
        let mut found = manual(facts, "PartialOrd", |on| facts.derives(on, "Ord"));
        found.extend(manual(facts, "Ord", |on| facts.derives(on, "PartialOrd")));
        found
    })
}

pub(super) fn expl_impl_clone_on_copy(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| manual(facts, "Clone", |on| facts.has(on, "Copy")))
}

pub(super) fn non_canonical_clone_impl(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| {
        let copy = |on: &str| facts.has(on, "Copy");
        facts
            .traits
            .iter()
            .filter(|t| t.name == "Clone" && !t.generic && copy(&t.on) && !body_is(t.block, "clone", |b| b == "{*self}"))
            .map(|t| Found::sure(t.item.span))
            .collect()
    })
}

pub(super) fn non_canonical_partial_ord_impl(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| {
        // Exactly the comparison of `Ord`: anything done with its result, such as `reverse`, disagrees with it.
        let plain = |name: &str| !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
        let canonical = |b: &str| {
            let some = b.strip_prefix("{Some(self.cmp(").and_then(|rest| rest.strip_suffix("))}"));
            let into = b.strip_prefix("{self.cmp(").and_then(|rest| rest.strip_suffix(").into()}"));
            some.or(into).is_some_and(plain)
        };
        facts
            .traits
            .iter()
            .filter(|t| t.name == "PartialOrd" && !t.generic && facts.has(&t.on, "Ord"))
            .filter(|t| !body_is(t.block, "partial_cmp", canonical))
            .map(|t| Found::sure(t.item.span))
            .collect()
    })
}

/// The `to_` methods that take `self` of a type that the scope shows to be `Copy`: the conversion reads a copy.
pub fn conversions_of_copy_types(root: &SyntaxNode) -> Vec<Span> {
    let found = run(root, |facts| {
        facts
            .inherent
            .iter()
            // A type written with a path is not the type of the same name in this scope.
            .filter(|(on, block)| facts.has(on, "Copy") && child(block, "type_").is_some_and(|t| !text(t).contains("::")))
            .flat_map(|(_, block)| children(block, "associatedItem"))
            .filter_map(function)
            .filter(|f| child(f, "identifier").is_some_and(|name| text(name).starts_with("to_")))
            .map(|f| Found::sure(f.span))
            .collect()
    });
    found.into_iter().map(|one| one.span).collect()
}

pub(super) fn new_without_default(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| {
        let mut found = Vec::new();
        for (on, block) in &facts.inherent {
            let bare = facts.defines(on) && !facts.has(on, "Default");
            for member in children(block, "associatedItem").filter(|m| is_bare_new(m, on) && bare) {
                found.push(Found::sure(member.span));
            }
        }
        found
    })
}

/// A public method that takes `self` (or `&self` with arguments) and returns `Self` without `#[must_use]`, on a type that is not `#[must_use]` itself.
pub(super) fn return_self_not_must_use(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| {
        let mut found = Vec::new();
        for item in facts.items.iter().copied() {
            let Some(block) = child(item, "visItem").and_then(|v| child(v, "implementation")).and_then(|i| child(i, "inherentImpl")) else { continue };
            let on = child(block, "type_").map(|t| last_segment(&text(t))).unwrap_or_default();
            if facts.must_use_type(&on) {
                continue;
            }
            found.extend(children(block, "associatedItem").filter(|m| is_unmarked_self_builder(m)).map(|m| Found::sure(m.span)));
        }
        found
    })
}

fn is_unmarked_self_builder(member: &SyntaxNode) -> bool {
    let marked = children(member, "outerAttribute").any(|a| text(a).starts_with("#[must_use"));
    let returns_self = |f: &SyntaxNode| {
        child(f, "functionReturnType").is_some_and(|r| text(r).trim_start_matches("->") == "Self")
    };
    !marked
        && is_public(member)
        && function(member).is_some_and(|f| {
            child(f, "functionParameters").is_some_and(changes_self) && returns_self(f)
        })
}

/// A receiver by value, or a borrowed one with an argument that says the change: `&self` alone
/// returns a new handle on shared state as often as a changed copy, and dropping a handle loses nothing.
fn changes_self(parameters: &SyntaxNode) -> bool {
    child(parameters, "selfParam").is_some_and(|receiver| {
        !text(receiver).starts_with('&') || child(parameters, "functionParam").is_some()
    })
}

pub(super) fn self_named_constructors(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| {
        let mut found = Vec::new();
        for (on, block) in &facts.inherent {
            let snake = snake_case(on);
            for member in children(block, "associatedItem").filter(|m| is_public_constructor(m, on, &snake)) {
                found.push(Found::sure(member.span));
            }
        }
        found
    })
}

pub(super) fn new_ret_no_self(root: &SyntaxNode) -> Vec<Found> {
    run(root, |facts| {
        let mut found = Vec::new();
        for (on, block) in &facts.inherent {
            for member in children(block, "associatedItem").filter(|m| is_new_of_other_type(m, on)) {
                found.push(Found::unsure(member.span));
            }
        }
        found
    })
}

/// A `new` without a receiver whose return type names neither `Self` nor the type of the impl; an alias could hide it.
fn is_new_of_other_type(member: &SyntaxNode, on: &str) -> bool {
    function(member).is_some_and(|f| {
        let named = child(f, "identifier").is_some_and(|i| text(i) == "new");
        let no_receiver = child(f, "functionParameters").is_none_or(|p| child(p, "selfParam").is_none());
        let mut tokens = Vec::new();
        child(f, "functionReturnType").into_iter().for_each(|r| leaves(r, &mut tokens));
        let mentions = tokens.iter().any(|t| text(t) == "Self" || text(t) == on);
        named && no_receiver && !mentions
    })
}

/// The trait impls of `name` for a type that `wanted` accepts, written by hand and without generic parameters.
fn manual(facts: &Facts, name: &str, wanted: impl Fn(&str) -> bool) -> Vec<Found> {
    facts
        .traits
        .iter()
        .filter(|t| t.name == name && !t.generic && wanted(&t.on))
        .map(|t| Found::sure(t.item.span))
        .collect()
}

fn run(root: &SyntaxNode, scan: Scan) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, scan, &mut found);
    found
}

fn visit(node: &SyntaxNode, scan: Scan, found: &mut Vec<Found>) {
    if children(node, "item").next().is_some() {
        found.extend(scan(&facts(node)));
    }
    node.children.iter().for_each(|c| visit(c, scan, found));
}

fn facts(scope: &SyntaxNode) -> Facts<'_> {
    let mut facts = Facts { types: Vec::new(), traits: Vec::new(), inherent: Vec::new(), items: Vec::new() };
    for item in children(scope, "item") {
        facts.items.push(item);
        let Some(visible) = child(item, "visItem") else { continue };
        if let Some(defined) = defined_type(visible) {
            facts.types.push((defined, derived(item), item));
        } else if !gated(item) {
            collect_impl(item, visible, &mut facts);
        }
    }
    facts
}

fn collect_impl<'a>(item: &'a SyntaxNode, visible: &'a SyntaxNode, facts: &mut Facts<'a>) {
    let Some(implementation) = child(visible, "implementation") else { return };
    if let Some(block) = child(implementation, "traitImpl") {
        let name = child(block, "typePath").map(|p| last_segment(&text(p))).unwrap_or_default();
        let on = child(block, "type_").map(|t| last_segment(&text(t))).unwrap_or_default();
        let generic = child(block, "genericParams").is_some();
        facts.traits.push(TraitImpl { item, block, name, on, generic });
    } else if let Some(block) = child(implementation, "inherentImpl") {
        let on = child(block, "type_").map(|t| last_segment(&text(t))).unwrap_or_default();
        if child(block, "genericParams").is_none() {
            facts.inherent.push((on, block));
        }
    }
}

/// The name of the struct, enum or union that `visible` defines.
fn defined_type(visible: &SyntaxNode) -> Option<String> {
    let definition = child(visible, "struct_").or_else(|| child(visible, "enumeration"))?;
    find(definition, "identifier").map(text)
}

/// The traits that the `derive` attributes of `item` name.
pub(super) fn derived(item: &SyntaxNode) -> Vec<String> {
    children(item, "outerAttribute")
        .map(text)
        .filter_map(|t| t.strip_prefix("#[derive(").map(str::to_owned))
        .flat_map(|rest| rest.trim_end_matches(")]").split(',').map(last_segment).collect::<Vec<_>>())
        .collect()
}

fn gated(item: &SyntaxNode) -> bool {
    children(item, "outerAttribute").any(|a| text(a).starts_with("#[cfg"))
}

/// The last path segment of `path`, without its generic arguments.
pub(super) fn last_segment(path: &str) -> String {
    let bare = path.split('<').next().unwrap_or_default();
    bare.rsplit("::").next().unwrap_or_default().trim_start_matches(['&', '*']).trim().to_owned()
}

/// Whether the body of the method `method` in `block` satisfies `accepts`; a block without it is accepted.
fn body_is(block: &SyntaxNode, method: &str, accepts: impl Fn(&str) -> bool) -> bool {
    children(block, "associatedItem")
        .filter_map(|m| child(m, "function_"))
        .filter(|f| child(f, "identifier").is_some_and(|i| text(i) == method))
        .all(|f| child(f, "blockExpression").is_some_and(|b| accepts(&text(b))))
}

fn function(member: &SyntaxNode) -> Option<&SyntaxNode> {
    child(member, "function_")
}

fn is_public(member: &SyntaxNode) -> bool {
    child(member, "visibility").is_some_and(|v| text(v) == "pub")
}

fn returns_own_type(function: &SyntaxNode, on: &str) -> bool {
    child(function, "functionReturnType").is_some_and(|r| {
        let written = text(r);
        let spelled = last_segment(written.trim_start_matches("->"));
        spelled == "Self" || spelled == on
    })
}

fn has_parameters(function: &SyntaxNode) -> bool {
    child(function, "functionParameters").is_some()
}

fn is_plain(function: &SyntaxNode) -> bool {
    child(function, "functionQualifiers").is_none_or(|q| !text(q).contains("unsafe") && !text(q).contains("async"))
}

fn is_bare_new(member: &SyntaxNode, on: &str) -> bool {
    is_public(member)
        && function(member).is_some_and(|f| {
            child(f, "identifier").is_some_and(|i| text(i) == "new")
                && !has_parameters(f)
                && is_plain(f)
                && child(f, "genericParams").is_none()
                && returns_own_type(f, on)
        })
}

fn is_public_constructor(member: &SyntaxNode, on: &str, snake: &str) -> bool {
    is_public(member)
        && function(member).is_some_and(|f| {
            child(f, "identifier").is_some_and(|i| text(i) == snake)
                && child(f, "functionParameters").is_none_or(|p| child(p, "selfParam").is_none())
                && returns_own_type(f, on)
        })
}

fn snake_case(name: &str) -> String {
    let mut out = String::new();
    for (index, letter) in name.chars().enumerate() {
        if letter.is_uppercase() && index > 0 {
            out.push('_');
        }
        out.extend(letter.to_lowercase());
    }
    out
}
