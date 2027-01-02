//! A field of a class annotated `@Immutable` that is not final, is an array, or has a well-known
//! mutable type, as Error Prone's Immutable does for the plain case. The short annotation counts
//! only when the file imports the annotation with its qualified name.
use crate::domain::checks::jnodes::{Member, holder_modifiers, imported, kid, members_of, modifiers, resolves};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const ERROR_PRONE: &str = "com.google.errorprone.annotations.Immutable";
const UTIL_TYPES: [&str; 16] = [
    "List",
    "ArrayList",
    "LinkedList",
    "Map",
    "HashMap",
    "TreeMap",
    "LinkedHashMap",
    "Set",
    "HashSet",
    "TreeSet",
    "LinkedHashSet",
    "Collection",
    "Deque",
    "ArrayDeque",
    "Queue",
    "Date",
];
const LANG_TYPES: [&str; 2] = ["StringBuilder", "StringBuffer"];

/// The finder of the immutable-class check; `annotations` are the qualified names that mark an
/// immutable class (none means Error Prone's) and `final_only` reports only a field that is not
/// final.
pub fn immutable(annotations: BTreeSet<String>, final_only: bool) -> FindBoxed {
    let marks = if annotations.is_empty() {
        BTreeSet::from([ERROR_PRONE.to_owned()])
    } else {
        annotations
    };
    Box::new(move |root, _| {
        let imports = imported(root);
        let mut hits = Vec::new();
        for visit in visits(root, &|kind| kind == "classDeclaration") {
            if !marked(&modifiers(&visit), &marks, &imports) {
                continue;
            }
            hits.extend(
                members_of(visit.node)
                    .iter()
                    .filter(|member| member.node.kind == "fieldDeclaration")
                    .filter(|member| !has(member, "static"))
                    .filter(|member| mutable(member, &imports, final_only))
                    .map(|member| report(member.node)),
            );
        }
        hits
    })
}

fn has(member: &Member<'_>, modifier: &str) -> bool {
    holder_modifiers(member.holder).iter().any(|m| m == modifier)
}

fn report(field: &SyntaxNode) -> Hit {
    let name = all_descendants(field)
        .into_iter()
        .find(|node| node.kind == "variableDeclaratorId")
        .map(text)
        .unwrap_or_default();
    Hit::with(field.span, name)
}

fn marked(modifiers: &[String], marks: &BTreeSet<String>, imports: &BTreeSet<String>) -> bool {
    modifiers.iter().any(|written| {
        marks.iter().any(|name| {
            written.starts_with(&format!("@{name}"))
                || (written.starts_with("@Immutable") && imports.contains(name))
        })
    })
}

fn mutable(member: &Member<'_>, imports: &BTreeSet<String>, final_only: bool) -> bool {
    if !has(member, "final") {
        return true;
    }
    if final_only {
        return false;
    }
    let Some(ty) = kid(member.node, "typeType") else {
        return false;
    };
    let written = text(ty);
    let simple = written.split('<').next().unwrap_or_default();
    written.ends_with(']')
        || (UTIL_TYPES.contains(&simple) && resolves(imports, simple, &format!("java.util.{simple}")))
        || LANG_TYPES.contains(&simple)
        || simple
            .strip_prefix("java.util.")
            .is_some_and(|rest| UTIL_TYPES.contains(&rest))
}
