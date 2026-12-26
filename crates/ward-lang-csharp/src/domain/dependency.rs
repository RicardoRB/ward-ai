//! The dependencies of C# files, by namespace: a file exports the namespaces it declares, a
//! `using` of a namespace imports it, and an import links to every other file that declares the
//! namespace it names (`CSharpFileSummarizer`, `CSharpNamespaceResolver`).

use crate::domain::flow::base_names;
use crate::domain::syntax::{child, children, has_token, name_text, text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary, Reference, SourceUnit, Span, Symbol, SyntaxNode};
use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer};

/// The kind of a declared namespace in a summary's exports.
pub const NAMESPACE_KIND: &str = "namespace";

/// Summarizes a C# file by its namespaces. An alias (`using M = N.T;`) is no import: it names a
/// type.
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharpFileSummarizer;

impl FileSummarizer for CSharpFileSummarizer {
    fn summarize(&self, unit: &SourceUnit, tree: &SyntaxNode) -> FileSummary {
        let mut namespaces = Vec::new();
        let mut usings = Vec::new();
        walk(tree, "", &mut namespaces, &mut usings);
        let mut summary = FileSummary::declarations(unit.path(), namespaces.clone(), usings, namespaces);
        // A file-scoped namespace holds the declarations that follow it, not only its children.
        let file_scope = child(tree, "compilation_unit")
            .into_iter()
            .flat_map(|unit| children(unit, "namespace_member_declaration"))
            .find_map(|member| child(member, "file_scoped_namespace_declaration"))
            .map_or_else(String::new, |found| declare(found, "", &mut Vec::new()));
        names(tree, &file_scope, &mut summary);
        summary
    }
}

fn walk(node: &SyntaxNode, scope: &str, namespaces: &mut Vec<Symbol>, usings: &mut Vec<Reference>) {
    if node.kind == "using_directive" {
        using(node, usings);
        return;
    }
    let inner = if matches!(node.kind.as_str(), "namespace_declaration" | "file_scoped_namespace_declaration") {
        declare(node, scope, namespaces)
    } else {
        scope.to_owned()
    };
    for c in &node.children {
        walk(c, &inner, namespaces, usings);
    }
}

const TYPE_DECLARATIONS: &[&str] = &["class_declaration", "struct_declaration", "union_declaration", "record_declaration", "interface_declaration"];

/// The types the file declares, its global usings and every capitalised name it writes, which is
/// how it can name a type.
fn names(node: &SyntaxNode, scope: &str, summary: &mut FileSummary) {
    let mut inner = scope.to_owned();
    match node.kind.as_str() {
        "namespace_declaration" => inner = declare(node, scope, &mut Vec::new()),
        "identifier" => {
            let name = text(node);
            if name.starts_with(char::is_uppercase) {
                summary.used_names.insert(name);
            }
        }
        "using_directive" if has_token(node, "global") => global_using(node, scope, summary),
        "method_declaration" if is_extension(node) => {
            // A call of an extension method names no type: its name links to the file.
            let method = child(node, "member_name").map(name_text);
            summary.declared_types.extend(method.map(|method| format!("{scope}.{method}")));
        }
        kind if TYPE_DECLARATIONS.contains(&kind) => {
            summary.declared_types.insert(format!("{scope}.{}", name_text(node)));
            summary.base_types.extend(base_names(node));
        }
        _ => {}
    }
    for c in &node.children {
        names(c, &inner, summary);
    }
}

/// A global alias is a type of every file; a global `using static` links every file to this one.
fn global_using(node: &SyntaxNode, scope: &str, summary: &mut FileSummary) {
    let Some(target) = child(node, "namespace_or_type_name").or_else(|| child(node, "type_")).map(text) else {
        return;
    };
    if has_token(node, "=") {
        summary.declared_types.insert(format!("{scope}.{}", name_text(node)));
        summary.global_imports.insert(target);
    } else if has_token(node, "static") {
        summary.global_imports.insert(format!("{STATIC_IMPORT}{target}"));
    } else {
        summary.global_imports.insert(target);
    }
}

fn is_extension(method: &SyntaxNode) -> bool {
    child(method, "parameter_list")
        .and_then(|list| child(list, "parameter"))
        .is_some_and(|first| children(first, "parameter_modifier").any(|word| text(word) == "this"))
}

const STATIC_IMPORT: &str = "static ";

/// Records the namespace and returns the scope its members are in.
fn declare(node: &SyntaxNode, scope: &str, namespaces: &mut Vec<Symbol>) -> String {
    let name = child(node, "qualified_identifier").map_or_else(
        || scope.to_owned(),
        |declared| {
            let declared = text(declared);
            if scope.is_empty() { declared } else { format!("{scope}.{declared}") }
        },
    );
    if name != scope {
        namespaces.push(Symbol { name: name.clone(), span: node.span, kind: NAMESPACE_KIND.to_owned(), detail: String::new() });
    }
    name
}

fn using(node: &SyntaxNode, usings: &mut Vec<Reference>) {
    if has_token(node, "=") {
        return;
    }
    if let Some(name) = child(node, "namespace_or_type_name").map(text).filter(|name| !name.contains('<')) {
        usings.push(Reference { specifier: name, span: node.span, deferred: false });
    }
}

/// Resolves a `using` to every other file that declares its namespace; a `using static` of a type
/// resolves through the longest namespace the name starts with.
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharpNamespaceResolver;

impl DependencyResolver for CSharpNamespaceResolver {
    fn flow_edges(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        type_edges(summaries)
    }

    fn resolve(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        let mut files: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for summary in summaries {
            for export in &summary.exports {
                files.entry(export.name.as_str()).or_default().push(summary.path.as_str());
            }
        }
        summaries
            .iter()
            .flat_map(|summary| {
                summary.imports.iter().flat_map(|using| {
                    declaring(&using.specifier, &files)
                        .iter()
                        .filter(|target| **target != summary.path)
                        .map(|target| DependencyEdge {
                            from: summary.path.clone(),
                            to: (*target).to_owned(),
                            reference: using.clone(),
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect()
    }
}

/// Links a file to the other files that declare a type it names, where it can see it: in its own
/// namespace or an enclosing one, in a namespace it or any file imports, or written in full. The
/// file of a type also links to the files that derive from it, whose methods a call through it can
/// reach.
fn type_edges(summaries: &[FileSummary]) -> Vec<DependencyEdge> {
    let mut types: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for summary in summaries {
        for declared in &summary.declared_types {
            let (namespace, name) = declared.rsplit_once('.').unwrap_or(("", declared));
            types.entry(name).or_default().push((namespace, summary.path.as_str()));
        }
    }
    let global: BTreeSet<&str> = summaries.iter().flat_map(|summary| summary.global_imports.iter().map(String::as_str)).collect();
    let bases: BTreeMap<&str, &BTreeSet<String>> = summaries.iter().map(|summary| (summary.path.as_str(), &summary.base_types)).collect();
    let mut edges: Vec<DependencyEdge> = summaries.iter().flat_map(|summary| named_types(summary, &types, &global)).collect();
    let importing = summaries.iter().filter(|summary| summary.global_imports.iter().any(|import| import.starts_with(STATIC_IMPORT)));
    let imported: Vec<DependencyEdge> = importing.flat_map(|holder| linked(summaries, holder)).collect();
    edges.extend(imported);
    let derived: Vec<DependencyEdge> = edges
        .iter()
        .filter(|edge| bases.get(edge.from.as_str()).is_some_and(|names| names.contains(&edge.reference.specifier)))
        .map(|edge| DependencyEdge { from: edge.to.clone(), to: edge.from.clone(), reference: edge.reference.clone() })
        .collect();
    edges.extend(derived);
    edges
}

/// An edge from every other file to `holder`.
fn linked<'s>(summaries: &'s [FileSummary], holder: &'s FileSummary) -> impl Iterator<Item = DependencyEdge> + 's {
    summaries.iter().filter(|summary| summary.path != holder.path).map(|summary| DependencyEdge {
        from: summary.path.clone(),
        to: holder.path.clone(),
        reference: Reference { specifier: STATIC_IMPORT.to_owned(), span: Span::NOWHERE, deferred: false },
    })
}

fn named_types(summary: &FileSummary, types: &BTreeMap<&str, Vec<(&str, &str)>>, global: &BTreeSet<&str>) -> Vec<DependencyEdge> {
    let mut visible: BTreeSet<&str> = global.clone();
    visible.insert("");
    visible.extend(summary.imports.iter().map(|using| using.specifier.as_str()));
    for export in &summary.exports {
        visible.extend(export.name.match_indices('.').map(|(dot, _)| &export.name[..dot]));
        visible.insert(&export.name);
    }
    let written = |namespace: &str| namespace.split('.').all(|part| summary.used_names.contains(part));
    let targets: BTreeSet<(&str, &str)> = summary
        .used_names
        .iter()
        .filter_map(|name| Some((name.as_str(), types.get(name.as_str())?)))
        .flat_map(|(name, found)| {
            found
                .iter()
                .filter(|(namespace, path)| *path != summary.path && (visible.contains(namespace) || written(namespace)))
                .map(move |(_, path)| (*path, name))
        })
        .collect();
    targets
        .into_iter()
        .map(|(path, name)| DependencyEdge {
            from: summary.path.clone(),
            to: path.to_owned(),
            reference: Reference { specifier: name.to_owned(), span: Span::NOWHERE, deferred: false },
        })
        .collect()
}

fn declaring<'f>(name: &str, files: &'f BTreeMap<&str, Vec<&str>>) -> &'f [&'f str] {
    let mut candidate = name;
    loop {
        if let Some(found) = files.get(candidate) {
            return found;
        }
        match candidate.rfind('.') {
            Some(dot) => candidate = &candidate[..dot],
            None => return &[],
        }
    }
}
