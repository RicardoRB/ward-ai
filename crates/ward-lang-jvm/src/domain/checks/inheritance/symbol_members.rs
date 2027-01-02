//! Java checks that compare the methods and fields a class declares with each other and with the
//! classes of the same file it extends.
use crate::domain::checks::jnodes::{kids, members_of, name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use crate::domain::checks::symbol_facts::{
    Method, Param, declared, extends, fields, identifier_texts, methods, modifier_texts, simple, types};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The most supertype links followed before the search gives up.
const MAX_SUPERTYPE_DEPTH: usize = 16;

const CALLS_EQUALS_MAY_MAKE: [&str; 9] =
    ["equals", "hashCode", "getClass", "compare", "deepEquals", "isInstance", "cast", "floatToIntBits", "doubleToLongBits"];

fn method_named<'a>(all: &'a [Method<'a>], wanted: &str, arguments: usize) -> Option<&'a Method<'a>> {
    let mut found = all.iter().filter(|m| m.name == wanted && m.params.len() == arguments);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

fn called_names(body: &SyntaxNode) -> Vec<String> {
    all_descendants(body).into_iter().filter(|n| n.kind == "methodCall").map(name).collect()
}

/// A field that `hashCode` reads and `equals` never mentions.
pub fn inconsistent_hash_code() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for (class, _) in types(root).into_iter().filter(|(c, _)| c.kind == "classDeclaration") {
            let all = methods(class);
            let (Some(equals), Some(hash)) = (method_named(&all, "equals", 1), method_named(&all, "hashCode", 0)) else {
                continue;
            };
            let (Some(equals_body), Some(hash_body)) = (equals.body, hash.body) else {
                continue;
            };
            if called_names(equals_body).iter().any(|c| !CALLS_EQUALS_MAY_MAKE.contains(&c.as_str())) || hands_over_this(equals_body) {
                continue;
            }
            let in_equals: BTreeSet<String> = identifier_texts(equals_body).into_iter().chain(equals.params.iter().map(|p| p.name.clone())).collect();
            let shadowing: BTreeSet<String> = hash.params.iter().map(|p| p.name.clone()).chain(locals(hash_body)).collect();
            let instance: BTreeSet<String> = fields(class).into_iter().filter(|(_, s, _)| !s).map(|(n, _, _)| n).collect();
            if !instance.iter().any(|f| in_equals.contains(f)) {
                continue;
            }
            for id in all_descendants(hash_body).into_iter().filter(|n| n.kind == "identifier") {
                let written = text(id);
                let cache = written.to_ascii_lowercase().contains("hash");
                if instance.contains(&written) && !cache && !in_equals.contains(&written) && !shadowing.contains(&written) {
                    hits.push(Hit::at(id.span));
                }
            }
        }
        hits
    })
}

/// Whether the body passes `this` to a call, as `equals` does when it delegates the comparison.
fn hands_over_this(body: &SyntaxNode) -> bool {
    all_descendants(body).into_iter().filter(|n| n.kind == "expressionList").any(|list| {
        list.children.iter().any(|e| e.kind == "expression" && text(e) == "this")
    })
}

/// The names a block declares as locals, lambda parameters and catch parameters.
pub(crate) fn locals(body: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(body)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId" || n.kind == "lambdaParameters")
        .flat_map(identifier_texts)
        .chain(all_descendants(body).into_iter().filter(|n| n.kind == "catchClause").filter_map(|c| c.child("identifier")).map(text))
        .collect()
}

fn order_differs(first: &[Param], second: &[Param]) -> bool {
    let common_first: Vec<usize> = first.iter().enumerate().filter(|(_, p)| second.contains(p)).map(|(i, _)| i).collect();
    let common_second: Vec<usize> = second.iter().enumerate().filter(|(_, p)| first.contains(p)).map(|(i, _)| i).collect();
    if common_first.len() < 2 {
        return false;
    }
    let ordered = |list: &[Param], at: &[usize]| at.iter().map(|i| list[*i].clone()).collect::<Vec<_>>();
    ordered(first, &common_first) != ordered(second, &common_second) || common_first != common_second
}

fn distinct(params: &[Param]) -> bool {
    params.iter().map(|p| (&p.ty, &p.name)).collect::<BTreeSet<_>>().len() == params.len()
}

/// An overload whose parameters shared with an earlier one stand elsewhere or in another order.
pub fn inconsistent_overloads() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for (class, _) in types(root) {
            let mut by_name: BTreeMap<String, Vec<Method<'_>>> = BTreeMap::new();
            for method in methods(class).into_iter().filter(|m| distinct(&m.params)) {
                by_name.entry(method.name.clone()).or_default().push(method);
            }
            for group in by_name.values().filter(|g| g.len() > 1) {
                for (at, later) in group.iter().enumerate().skip(1) {
                    if group[..at].iter().any(|earlier| order_differs(&earlier.params, &later.params)) {
                        hits.push(Hit::at(later.identifier().span));
                    }
                }
            }
        }
        hits
    })
}

fn supers_in_file<'a>(class: &SyntaxNode, all: &[(&'a SyntaxNode, String)]) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    let mut current = extends(class);
    while let Some(parent) = current.and_then(|n| declared(all, &n)) {
        if found.iter().any(|f: &&SyntaxNode| std::ptr::eq(*f, parent)) {
            break;
        }
        found.push(parent);
        current = extends(parent);
    }
    found
}

fn same_signature(first: &Method<'_>, second: &Method<'_>) -> bool {
    first.name == second.name
        && first.params.iter().map(|p| &p.ty).eq(second.params.iter().map(|p| &p.ty))
        && !first.has("static")
        && !second.has("static")
}

/// The methods `candidate` accepts that override, by `overrides(parent_method, method)`, a method
/// of a class this file declares above their class.
fn overrides_in_file(
    root: &SyntaxNode,
    candidate: fn(&Method<'_>) -> bool,
    overrides: fn(&Method<'_>, &Method<'_>) -> bool,
) -> Vec<Hit> {
    let all = types(root);
    let mut hits = Vec::new();
    for (class, _) in all.iter().filter(|(c, _)| c.kind == "classDeclaration") {
        let supers: Vec<Method<'_>> = supers_in_file(class, &all).into_iter().flat_map(methods).collect();
        for method in methods(class).iter().filter(|m| candidate(m)) {
            if supers.iter().any(|s| overrides(s, method)) {
                hits.push(Hit::at(method.identifier().span));
            }
        }
    }
    hits
}

/// Whether the body is one `synchronized (this)` block, or one call of the overridden method,
/// which holds the lock itself.
fn delegates_under_lock(method: &Method<'_>) -> bool {
    let block = method.body.map(|body| body.child("block").unwrap_or(body));
    let statements = block.map(|b| kids(b, "blockStatement")).unwrap_or_default();
    let [only] = statements.as_slice() else {
        return false;
    };
    let Some(statement) = only.child("statement") else {
        return false;
    };
    let locks = statement.children.first().is_some_and(|c| c.kind == "'synchronized'");
    if locks {
        return statement.child("expression").is_some_and(|lock| text(lock) == "this");
    }
    // Passing on its own parameters, in order: another overload may hold no lock.
    let parameters: Vec<&str> = method.params.iter().map(|p| p.name.as_str()).collect();
    statement.child("expression").is_some_and(|call| {
        let Some(made) = call.child("methodCall") else {
            return false;
        };
        let passed: Vec<String> = made.child("arguments")
            .and_then(|arguments| arguments.child("expressionList"))
            .map(|list| kids(list, "expression").into_iter().map(text).collect())
            .unwrap_or_default();
        call.child("expression").is_some_and(|receiver| text(receiver) == "super")
            && made.child("identifier").is_some_and(|n| text(n) == method.name)
            && passed == parameters
    })
}

/// A method that overrides a synchronized method of a class of this file without being synchronized.
pub fn unsynchronized_overrides_synchronized() -> FindBoxed {
    Box::new(|root, _| {
        overrides_in_file(
            root,
            |m| !m.has("synchronized") && !m.has("static") && !delegates_under_lock(m),
            |s, method| s.has("synchronized") && !s.has("private") && same_signature(s, method),
        )
    })
}

fn swapped(own: &[Param], parent: &[Param]) -> bool {
    own.iter().enumerate().any(|(i, p)| p.name != parent[i].name && parent.iter().enumerate().any(|(j, q)| j != i && q.name == p.name))
}

/// An overriding method that names its parameters like the overridden one but in another order.
pub fn overriding_method_inconsistent_argument_names() -> FindBoxed {
    Box::new(|root, _| {
        overrides_in_file(
            root,
            |m| !m.params.is_empty(),
            |s, method| same_signature(s, method) && !s.has("private") && swapped(&method.params, &s.params),
        )
    })
}

const KNOWN_PARENTS: [(&str, &str); 28] = [
    ("FileNotFoundException", "IOException"),
    ("EOFException", "IOException"),
    ("MalformedURLException", "IOException"),
    ("UnsupportedEncodingException", "IOException"),
    ("SocketException", "IOException"),
    ("IOException", "Exception"),
    ("RuntimeException", "Exception"),
    ("Exception", "Throwable"),
    ("Error", "Throwable"),
    ("IllegalArgumentException", "RuntimeException"),
    ("IllegalStateException", "RuntimeException"),
    ("NumberFormatException", "IllegalArgumentException"),
    ("NullPointerException", "RuntimeException"),
    ("UnsupportedOperationException", "RuntimeException"),
    ("UncheckedIOException", "RuntimeException"),
    ("IndexOutOfBoundsException", "RuntimeException"),
    ("ArrayIndexOutOfBoundsException", "IndexOutOfBoundsException"),
    ("ClassNotFoundException", "ReflectiveOperationException"),
    ("ReflectiveOperationException", "Exception"),
    ("InterruptedException", "Exception"),
    ("TimeoutException", "Exception"),
    ("SQLException", "Exception"),
    ("ExecutionException", "Exception"),
    ("GeneralSecurityException", "Exception"),
    ("NoSuchAlgorithmException", "GeneralSecurityException"),
    ("URISyntaxException", "Exception"),
    ("ParseException", "Exception"),
    ("CloneNotSupportedException", "Exception"),
];

pub(crate) fn parent_of(wanted: &str, all: &[(&SyntaxNode, String)]) -> Option<String> {
    match declared(all, wanted) {
        Some(class) => extends(class),
        None if all.iter().any(|(_, n)| n == wanted) => None,
        None => KNOWN_PARENTS.iter().find(|(child, _)| *child == wanted).map(|(_, parent)| (*parent).to_owned()),
    }
}

pub(crate) fn is_subtype(child: &str, ancestor: &str, all: &[(&SyntaxNode, String)]) -> bool {
    let mut current = parent_of(child, all);
    for _ in 0..MAX_SUPERTYPE_DEPTH {
        match current {
            Some(parent) if parent == ancestor => return true,
            Some(parent) => current = parent_of(&parent, all),
            None => return false,
        }
    }
    false
}

/// A name of a `throws` clause that repeats another or is a subtype of another.
pub fn redundant_throws() -> FindBoxed {
    Box::new(|root, _| {
        let all = types(root);
        let mut hits = Vec::new();
        for list in visits(root, &|k| k == "qualifiedNameList") {
            let listed = kids(list.node, "qualifiedName");
            let written: Vec<String> = listed.iter().map(|q| text(q)).collect();
            for (i, node) in listed.iter().enumerate() {
                let own = &written[i];
                let simple_name = simple(own);
                let redundant = written.iter().enumerate().any(|(j, other)| {
                    j != i && (other == own && j < i || (other != own && is_subtype(simple_name, simple(other), &all)))
                });
                if redundant && (!own.contains('.') || own.starts_with("java.")) {
                    hits.push(Hit::at(node.span));
                }
            }
        }
        hits
    })
}

fn private_member_types(class: &SyntaxNode) -> BTreeSet<String> {
    members_of(class)
        .into_iter()
        .filter(|m| matches!(m.node.kind.as_str(), "classDeclaration" | "enumDeclaration" | "recordDeclaration" | "interfaceDeclaration"))
        .filter(|m| modifier_texts(m.holder).iter().any(|x| x == "private"))
        .map(|m| name(m.node))
        .collect()
}

fn signature_types(member: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut parts: Vec<&SyntaxNode> = Vec::new();
    if let Some(returned) = member.child("typeTypeOrVoid") {
        parts.push(returned);
    }
    if let Some(list) = member.child("formalParameters") {
        parts.extend(all_descendants(list).into_iter().filter(|n| n.kind == "typeType"));
    }
    if member.kind == "fieldDeclaration" {
        parts.extend(member.child("typeType"));
    }
    parts
}

/// A private nested type written in the signature of a member that is not private.
pub fn exposed_private_type() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            let hidden = private_member_types(visit.node);
            let reachable = !visit.ancestors.iter().any(|a| a.kind == "classBodyDeclaration" && modifier_texts(a).iter().any(|m| m == "private"));
            if hidden.is_empty() || !reachable {
                continue;
            }
            for member in members_of(visit.node) {
                let kinds = ["methodDeclaration", "fieldDeclaration", "constructorDeclaration"];
                if !kinds.contains(&member.node.kind.as_str()) || modifier_texts(member.holder).iter().any(|m| m == "private") {
                    continue;
                }
                for part in signature_types(member.node) {
                    hits.extend(all_descendants(part).into_iter().filter(|n| n.kind == "typeIdentifier" && hidden.contains(&text(n))).map(|n| Hit::at(n.span)));
                }
            }
        }
        hits
    })
}

/// A static method that repeats an instance method of its class with the class as first parameter.
pub fn ambiguous_method_reference() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for (class, class_name) in types(root).into_iter().filter(|(c, _)| c.kind == "classDeclaration") {
            let all = methods(class);
            for fixed in all.iter().filter(|m| m.has("static") && m.params.first().is_some_and(|p| simple(&p.ty) == class_name)) {
                let rest: Vec<&String> = fixed.params[1..].iter().map(|p| &p.ty).collect();
                if all.iter().any(|m| !m.has("static") && m.name == fixed.name && m.params.iter().map(|p| &p.ty).eq(rest.iter().copied())) {
                    hits.push(Hit::at(fixed.identifier().span));
                }
            }
        }
        hits
    })
}
