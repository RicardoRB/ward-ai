//! Where a piece of code runs: while the object that holds a map is built, which happens once and
//! before the object is shared, or at any time.
use crate::domain::checks::jnodes::{holder_modifiers, kid, name};
use crate::domain::checks::style_nodes::{TYPE_KINDS, call_name};
use super::names::{MEMBER, MethodKey, called_method, method_owner};
use super::{Access, Scan, Subject};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

/// The methods that run the function they are given before they return, or, for a stream, before
/// the statement that collects it ends.
const RUNS_AT_ONCE: [&str; 29] = [
    "forEach", "forEachOrdered", "map", "mapToInt", "mapToLong", "mapToObj", "flatMap", "filter", "peek", "anyMatch", "allMatch",
    "noneMatch", "reduce", "collect", "toMap", "groupingBy", "takeWhile", "dropWhile", "compute", "computeIfAbsent",
    "computeIfPresent", "merge", "replaceAll", "removeIf", "ifPresent", "ifPresentOrElse", "orElseGet", "sort", "sorted",
];

pub(super) enum Place {
    /// An initializer, or a constructor of the object that holds the field.
    Safe,
    /// Code that may run at any time.
    Unsafe,
    /// A private method, safe when every call of it is.
    Method(MethodKey),
}

/// Whether `node` is a lambda or a method reference that is kept for later: one that is not an
/// argument of a call that runs it at once.
pub(super) fn is_deferred(node: &SyntaxNode, above: &[&SyntaxNode]) -> bool {
    let function = node.children.iter().any(|c| c.kind == "lambdaExpression" || c.kind == "'::'");
    function && !runs_at_once(above)
}

fn runs_at_once(above: &[&SyntaxNode]) -> bool {
    let [.., call, arguments, list] = above else { return false };
    list.kind == "expressionList"
        && arguments.kind == "arguments"
        && call.kind == "methodCall"
        && RUNS_AT_ONCE.contains(&call_name(call).as_str())
}

/// Where the code of `visit` runs. A lambda or a method reference that runs at once runs where it
/// is written, and so does the initializer of an anonymous or local class; a method of one may run
/// at any later time.
pub(super) fn place(visit: &Visit<'_>, subject: &Subject<'_>) -> Place {
    if is_deferred(visit.node, &visit.ancestors) {
        return Place::Unsafe;
    }
    for (at, node) in visit.ancestors.iter().enumerate().rev() {
        if is_deferred(node, &visit.ancestors[..at]) {
            return Place::Unsafe;
        }
        if node.kind != MEMBER {
            continue;
        }
        let Some(owner) = at.checked_sub(1).and_then(|up| visit.ancestors.get(up)) else { continue };
        let transient = is_transient(&visit.ancestors[..at]);
        let declared = kid(node, "memberDeclaration").and_then(|m| m.children.first());
        match declared.map(|d| d.kind.as_str()) {
            Some("methodDeclaration" | "genericMethodDeclaration") if transient => return Place::Unsafe,
            Some("methodDeclaration" | "genericMethodDeclaration") => return method_place(node, owner, declared),
            Some("fieldDeclaration") if !transient => return field_place(node, owner, subject),
            None | Some("constructorDeclaration" | "genericConstructorDeclaration") if !transient => {
                return built_place(node, declared.is_none(), owner, subject);
            }
            _ => {}
        }
    }
    Place::Unsafe
}

/// Whether the innermost class of these ancestors is anonymous or local.
fn is_transient(ancestors: &[&SyntaxNode]) -> bool {
    let Some(at) = ancestors.iter().rposition(|a| TYPE_KINDS.contains(&a.kind.as_str()) || a.kind == "classCreatorRest") else {
        return false;
    };
    ancestors[at].kind == "classCreatorRest" || ancestors[..at].iter().any(|a| a.kind == "blockStatement")
}

fn method_place(member: &SyntaxNode, owner: &SyntaxNode, declared: Option<&SyntaxNode>) -> Place {
    match declared {
        Some(method) if holder_modifiers(member).iter().any(|m| m == "private") => {
            Place::Method((owner.span.start_offset(), name(kid(method, "methodDeclaration").unwrap_or(method))))
        }
        _ => Place::Unsafe,
    }
}

/// An initializer of a static field fills a static map, and one of a field of the same object an
/// instance map; the class must be the one that declares the map, since another initializes later.
fn field_place(member: &SyntaxNode, owner: &SyntaxNode, subject: &Subject<'_>) -> Place {
    let is_static = holder_modifiers(member).iter().any(|m| m == "static");
    safe_when(is_static == subject.is_static && std::ptr::eq(owner, subject.body))
}

/// An initializer block or a constructor of the class that declares the map: safe for a static map
/// only when it is a static block, and for an instance map only when it builds the object.
fn built_place(member: &SyntaxNode, is_block: bool, owner: &SyntaxNode, subject: &Subject<'_>) -> Place {
    let static_block = is_block && member.children.iter().any(|c| c.kind == "'static'");
    safe_when(static_block == subject.is_static && std::ptr::eq(owner, subject.body))
}

fn safe_when(safe: bool) -> Place {
    if safe { Place::Safe } else { Place::Unsafe }
}

/// The private methods of the file that only safe places call, directly or through each other, of
/// those that the accesses depend on. A method with no call here may be called in a way that is not
/// seen, so it is not one.
pub(super) fn safe_methods(scan: &Scan<'_>, subject: &Subject<'_>, accesses: &[Access<'_>]) -> BTreeSet<MethodKey> {
    let mut wanted: Vec<MethodKey> = accesses.iter().filter_map(|access| called_from(&access.place)).collect();
    if wanted.is_empty() {
        return BTreeSet::new();
    }
    let calls = call_sites(scan);
    let mut sites: BTreeMap<MethodKey, Vec<Place>> = BTreeMap::new();
    while let Some(method) = wanted.pop() {
        if sites.contains_key(&method) {
            continue;
        }
        let Some(found) = calls.get(&method) else { continue };
        let places: Vec<Place> = found.iter().map(|site| place(site.visit(scan), subject)).collect();
        wanted.extend(places.iter().filter_map(called_from));
        sites.insert(method, places);
    }
    let mut safe: BTreeSet<MethodKey> = sites.keys().cloned().collect();
    loop {
        let before = safe.len();
        let unsafe_now: Vec<MethodKey> = safe.iter().filter(|method| !only_safe(&sites[*method], &safe)).cloned().collect();
        unsafe_now.iter().for_each(|method| {
            safe.remove(method);
        });
        if safe.len() == before {
            return safe;
        }
    }
}

fn called_from(place: &Place) -> Option<MethodKey> {
    match place {
        Place::Method(method) => Some(method.clone()),
        Place::Safe | Place::Unsafe => None,
    }
}

/// A call, or a reference to a method, by where it is in the scan.
#[derive(Clone, Copy)]
pub(super) enum Site {
    Call(usize),
    Reference(usize),
}

impl Site {
    fn visit<'s, 'a>(self, scan: &'s Scan<'a>) -> &'s Visit<'a> {
        match self {
            Self::Call(at) => &scan.calls[at],
            Self::Reference(at) => &scan.expressions[at],
        }
    }
}

/// Where each method of the file is called, or referred to as a function: read once for the file,
/// when a field first asks.
fn call_sites<'s>(scan: &'s Scan<'_>) -> &'s BTreeMap<MethodKey, Vec<Site>> {
    scan.sites.get_or_init(|| {
        let mut sites: BTreeMap<MethodKey, Vec<Site>> = BTreeMap::new();
        for (at, call) in scan.calls.iter().enumerate() {
            if let Some((body, method)) = called_method(call) {
                sites.entry((body.span.start_offset(), method)).or_default().push(Site::Call(at));
            }
        }
        for (at, reference) in scan.expressions.iter().enumerate() {
            if let [receiver, colons, method] = reference.node.children.as_slice()
                && colons.kind == "'::'"
                && let Some(body) = method_owner(&reference.ancestors, Some(&text(receiver)), &text(method))
            {
                sites.entry((body.span.start_offset(), text(method))).or_default().push(Site::Reference(at));
            }
        }
        sites
    })
}

fn only_safe(sites: &[Place], safe: &BTreeSet<MethodKey>) -> bool {
    sites.iter().all(|site| match site {
        Place::Safe => true,
        Place::Unsafe => false,
        Place::Method(method) => safe.contains(method),
    })
}
