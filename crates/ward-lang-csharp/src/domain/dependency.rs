//! The dependencies of C# files, by namespace: a file exports the namespaces it declares, a
//! `using` of a namespace imports it, and an import links to every other file that declares the
//! namespace it names (`CSharpFileSummarizer`, `CSharpNamespaceResolver`).

use crate::domain::syntax::{child, has_token, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary, Reference, SourceUnit, Symbol, SyntaxNode};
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
        FileSummary::declarations(unit.path(), namespaces.clone(), usings, namespaces)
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
        usings.push(Reference { specifier: name, span: node.span, type_checking: false });
    }
}

/// Resolves a `using` to every other file that declares its namespace; a `using static` of a type
/// resolves through the longest namespace the name starts with.
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharpNamespaceResolver;

impl DependencyResolver for CSharpNamespaceResolver {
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
