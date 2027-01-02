//! Unlocked writes of shared fields, and fields shared with a thread the class starts.
use crate::domain::checks::concurrency::field_scan::{
    Access, Field, FieldAccessScan, Kind, Lock, declared_names, imports_of, multi_threaded,
    not_thread_safe, regex,
};
use crate::domain::checks::jnodes::{imported, kid, kids, members_of, modifiers, resolves};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// What `shared-variable` reports.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// A read-modify-write of a shared field.
    Arithmetic,
    /// A plain write of a long or double.
    Wide,
    /// A plain write of another primitive.
    Stale,
}

impl Mode {
    /// The mode of a rule's `mode` option.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "arithmetic" => Some(Self::Arithmetic),
            "wide" => Some(Self::Wide),
            "stale" => Some(Self::Stale),
            _ => None,
        }
    }
}

const PRIMITIVES: [&str; 8] = [
    "byte", "short", "int", "long", "float", "double", "char", "boolean",
];
const BOXED: [&str; 8] = [
    "Byte",
    "Short",
    "Integer",
    "Long",
    "Float",
    "Double",
    "Character",
    "Boolean",
];

fn classify(write: &Access<'_>, field: &Field) -> Option<Mode> {
    let ty = field.ty.as_str();
    let primitive = PRIMITIVES.contains(&ty);
    if write.arithmetic && (primitive || BOXED.contains(&ty)) {
        return Some(Mode::Arithmetic);
    }
    if field.has("volatile") || !primitive || write.arithmetic {
        return None;
    }
    Some(if ["long", "double"].contains(&ty) {
        Mode::Wide
    } else {
        Mode::Stale
    })
}

fn reported(scan: &FieldAccessScan<'_>, write: &Access<'_>, mode: Mode) -> bool {
    let Some(field) = scan.fields.get(&write.field) else {
        return false;
    };
    write.kind == Kind::Write
        && write.lock == Lock::None
        && !field.has("final")
        && classify(write, field) == Some(mode)
        && scan.reachable(&write.method)
        && scan.accesses.iter().any(|read| {
            read.field == write.field
                && read.kind == Kind::Read
                && read.lock == Lock::None
                && read.method != write.method
                && scan.reachable(&read.method)
        })
}

/// An unlocked write of a field of a class that other code runs in several threads.
pub fn shared_variable(mode: Mode) -> FindBoxed {
    Box::new(move |root, _| {
        let imports = imports_of(root);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            if not_thread_safe(&modifiers(&visit)) || !multi_threaded(visit.node, &imports) {
                continue;
            }
            let scan = FieldAccessScan::new(visit.node);
            hits.extend(
                scan.accesses
                    .iter()
                    .filter(|access| reported(&scan, access, mode))
                    .map(|access| Hit::with(access.node.span, access.field.clone())),
            );
        }
        hits
    })
}

// ---- thread-resource ----

#[derive(Clone)]
struct Region<'a> {
    key: String,
    node: &'a SyntaxNode,
    shadow: BTreeSet<String>,
    synced: bool,
}

fn methods_of<'a>(class: &'a SyntaxNode) -> BTreeMap<String, Region<'a>> {
    let mut found = BTreeMap::new();
    for member in members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == members::METHOD)
    {
        let key = crate::domain::checks::jnodes::name(member.node);
        let synced = crate::domain::checks::jnodes::holder_modifiers(member.holder)
            .iter()
            .any(|m| m == "synchronized");
        found.entry(key.clone()).or_insert_with(|| Region {
            key,
            node: member.node,
            shadow: declared_names(member.node),
            synced,
        });
    }
    found
}

fn is_thread(visit: &ward_analysis_engine::domain::check::Visit<'_>) -> bool {
    let created = kid(visit.node, "createdName").map(text).unwrap_or_default();
    let hook = visit.ancestors.iter().any(|n| {
        n.kind == "methodCall"
            && kid(n, "identifier").is_some_and(|id| text(id) == "addShutdownHook")
    });
    (created == "Thread" || created == "java.lang.Thread") && !hook
}

fn first_argument(creator: &SyntaxNode) -> Option<&SyntaxNode> {
    let list = kid(
        kid(kid(creator, "classCreatorRest")?, "arguments")?,
        "expressionList",
    )?;
    kids(list, "expression").into_iter().next()
}

fn seed<'a>(
    argument: &'a SyntaxNode,
    shadow: &BTreeSet<String>,
    methods: &BTreeMap<String, Region<'a>>,
) -> Option<Region<'a>> {
    if argument.children.len() == 1 && argument.children[0].kind == "lambdaExpression" {
        let lambda = &argument.children[0];
        let body = lambda.children.last()?;
        return Some(Region {
            key: format!("lambda@{}", lambda.span.start_offset()),
            node: body,
            shadow: shadow.clone(),
            synced: false,
        });
    }
    let reference = regex("^this::(\\w+)$").captures(&text(argument))?;
    methods.get(reference.text(1)).cloned()
}

fn seeds<'a>(class: &'a SyntaxNode, methods: &BTreeMap<String, Region<'a>>) -> Vec<Region<'a>> {
    let mut found = Vec::new();
    for member in members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == members::METHOD)
    {
        let shadow = declared_names(member.node);
        for visit in visits(member.node, &|k| k == "creator") {
            if let Some(region) = is_thread(&visit)
                .then(|| first_argument(visit.node))
                .flatten()
                .and_then(|a| seed(a, &shadow, methods))
            {
                found.push(region);
            }
        }
    }
    found
}

fn shared(field: &Field, imports: &BTreeSet<String>, class_text: &str) -> bool {
    let bare = field.ty.split('<').next().unwrap_or_default();
    let simple = bare.rsplit('.').next().unwrap_or_default();
    let atomic = simple.starts_with("Atomic")
        && (bare.starts_with("java.util.concurrent.atomic.")
            || resolves(
                imports,
                simple,
                &format!("java.util.concurrent.atomic.{simple}"),
            ));
    let wrapped = regex(&format!(
        "(?:this\\.)?\\Q{}\\E=Collections\\.synchronized",
        field.name
    ))
    .is_match(class_text);
    !atomic && !wrapped
}

fn unsafe_accesses(accesses: &[&Access<'_>]) -> bool {
    let modified = accesses.iter().any(|a| a.kind == Kind::Write);
    let call = accesses.iter().any(|a| a.kind == Kind::Read);
    let unlocked = accesses.iter().any(|a| a.lock == Lock::None);
    let distinct: BTreeSet<&str> = accesses.iter().map(|a| a.method.as_str()).collect();
    modified && call && unlocked && distinct.len() > 1
}

fn report(class: &SyntaxNode, imports: &BTreeSet<String>) -> Vec<Hit> {
    let mut scan = FieldAccessScan::fields_only(class);
    let methods = methods_of(class);
    let mut queue: std::collections::VecDeque<Region<'_>> = seeds(class, &methods).into();
    let mut seen = BTreeSet::new();
    while let Some(region) = queue.pop_front() {
        if !seen.insert(region.key.clone()) {
            continue;
        }
        let base = if region.synced {
            Lock::This
        } else {
            Lock::None
        };
        scan.scan_region(region.node, base, &region.key, &region.shadow);
        for callee in scan.callees(&region.key) {
            if let Some(next) = methods.get(&callee) {
                queue.push_back(next.clone());
            }
        }
    }
    let class_text = text(class);
    let mut hits = Vec::new();
    for field in scan
        .fields
        .values()
        .filter(|f| shared(f, imports, &class_text))
    {
        let accesses: Vec<&Access<'_>> = scan
            .accesses
            .iter()
            .filter(|a| a.field == field.name && (a.kind == Kind::Write || a.receiver))
            .collect();
        if unsafe_accesses(&accesses) {
            hits.extend(
                accesses
                    .iter()
                    .map(|a| Hit::with(a.node.span, field.name.clone())),
            );
        }
    }
    hits
}

/// A field that a started thread shares with its class without a lock.
pub fn thread_resource() -> FindBoxed {
    Box::new(|root, _| {
        let imports = imported(root);
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .flat_map(|visit| report(visit.node, &imports))
            .collect()
    })
}
