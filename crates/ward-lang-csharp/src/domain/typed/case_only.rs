//! `identifiers-differ-by-case-only`: two externally visible identifiers of one scope that differ
//! only by letter case, as a case-insensitive language cannot tell them apart: types of one
//! namespace, members of one type, parameters of one method. The later one is reported. Nothing
//! outside the file is read, so a clash with a declaration elsewhere goes unreported.

use super::tree::{Member, type_declarations};
use crate::domain::syntax::{child, children, name_text, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("identifiers-differ-by-case-only", identifiers_differ_by_case_only),
];

/// The span of each identifier that repeats an earlier one in another case.
#[must_use]
pub fn identifiers_differ_by_case_only(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    types_of_namespaces(root, &mut found);
    for decl in type_declarations(root).iter().filter(|d| d.externally_visible) {
        clashes(decl.members.iter().filter(|m| visible(m)).flat_map(member_names), &mut found);
        for method in decl.members.iter().filter(|m| visible(m) && m.body.kind == "method_declaration") {
            clashes(parameters(method.body), &mut found);
        }
    }
    found
}

fn visible(member: &Member<'_>) -> bool {
    member.mods.contains("public") || member.mods.contains("protected")
}

/// Reports each name whose lower case an earlier, different name already has.
fn clashes(names: impl Iterator<Item = (String, Span)>, found: &mut Vec<Span>) {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for (name, span) in names {
        match seen.get(&name.to_lowercase()) {
            Some(first) if *first != name => found.push(span),
            Some(_) => {}
            None => {
                seen.insert(name.to_lowercase(), name);
            }
        }
    }
}

/// The names a member declares, with the place of each; an explicit interface member declares none.
fn member_names<'a>(member: &'a Member<'a>) -> Vec<(String, Span)> {
    let body = member.body;
    match body.kind.as_str() {
        "method_declaration" | "property_declaration" | "indexer_declaration" | "event_declaration" | "delegate_declaration" => {
            let Some(name) = child(body, "member_name").filter(|n| children(n, "identifier").count() == 1) else {
                return declarators(body);
            };
            vec![(name_text(name), name.span)]
        }
        "field_declaration" | "constant_declaration" => declarators(body),
        _ => Vec::new(),
    }
}

fn declarators(node: &SyntaxNode) -> Vec<(String, Span)> {
    node.children
        .iter()
        .filter(|c| c.kind.ends_with("_declarators"))
        .flat_map(|list| list.children.iter())
        .filter_map(|d| child(d, "identifier").map(|id| (text(id), id.span)))
        .collect()
}

fn parameters(method: &SyntaxNode) -> impl Iterator<Item = (String, Span)> + '_ {
    child(method, "parameter_list").into_iter().flat_map(|list| children(list, "parameter")).filter_map(|p| child(p, "identifier").map(|id| (text(id), id.span)))
}

/// The types that one namespace, or the file, declares directly.
fn types_of_namespaces(node: &SyntaxNode, found: &mut Vec<Span>) {
    if matches!(node.kind.as_str(), "compilation_unit" | "namespace_body") {
        let declared = children(node, "namespace_member_declaration").filter_map(|m| child(m, "type_declaration")).filter(|t| children(t, "modifier").any(|m| text(m) == "public"));
        clashes(declared.filter_map(type_name), found);
    }
    node.children.iter().for_each(|c| types_of_namespaces(c, found));
}

fn type_name(declaration: &SyntaxNode) -> Option<(String, Span)> {
    let inner = child(declaration, "type_declaration_body")?.children.first()?;
    let name = child(inner, "identifier")?;
    Some((text(name), name.span))
}
