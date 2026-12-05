//! Checks on private members the file never uses.
use super::jsyntax::{annotations_of, class_members, method_of, name_of, parameter_count};
use super::support::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const FRAMEWORK_ANNOTATIONS: [&str; 4] = ["Deprecated", "PostConstruct", "PreDestroy", "Include"];
const SERIALIZATION: [&str; 5] = ["readObject", "readObjectNoData", "writeObject", "readResolve", "writeReplace"];

fn called_names(root: &SyntaxNode) -> BTreeSet<String> {
    let nodes = all_descendants(root);
    let mut names: BTreeSet<String> = nodes
        .iter()
        .filter(|n| n.kind == "methodCall")
        .flat_map(|call| call.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect();
    for node in &nodes {
        let after = node.children.iter().position(|c| c.kind == "'::'").map(|at| &node.children[at + 1..]);
        if let Some(name) = after.and_then(|rest| rest.iter().find(|p| p.kind == "identifier")) {
            names.insert(text(name));
        }
    }
    names
}

fn is_method_source(annotation: &SyntaxNode) -> bool {
    let written = text(annotation);
    let name = written.split('(').next().unwrap_or(&written);
    name.rsplit('.').next().unwrap_or(name).replace('@', "") == "MethodSource"
}

fn method_sources(root: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "annotation" && is_method_source(n))
        .flat_map(all_descendants)
        .filter(|n| n.kind == "STRING_LITERAL")
        .map(|n| {
            let written = text(n).replace('"', "");
            written.split_once('#').map_or(written.clone(), |(_, after)| after.to_owned()).replace("()", "")
        })
        .collect()
}

fn is_private(member: &SyntaxNode) -> bool {
    member.children.iter().any(|c| c.kind == "modifier" && text(c) == "private")
}

/// A private method no call or method reference of the file names.
pub fn unused_private_method() -> FindBoxed {
    Box::new(|root, _| {
        let called = called_names(root);
        let sources = method_sources(root);
        visits(root, &|k| k == "classBody")
            .into_iter()
            .flat_map(|visit| class_members(visit.node))
            .filter(|member| is_private(member))
            .filter(|member| annotations_of(member).is_disjoint(&FRAMEWORK_ANNOTATIONS.iter().map(|a| (*a).to_owned()).collect()))
            .filter_map(|member| method_of(member))
            .filter(|method| {
                let name = name_of(method);
                !called.contains(&name)
                    && !SERIALIZATION.contains(&name.as_str())
                    && !(parameter_count(method) == 0 && sources.contains(&name))
            })
            .map(|method| Hit::with(method.span, name_of(method)))
            .collect()
    })
}
