//! A one-letter parameter of a trait implementation that the trait of the file names so: another name would disagree
//! with the declaration.
use crate::domain::trees::{all, child, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The parameter patterns of the file's implementations that keep a name of their trait.
pub fn trait_parameter_names(root: &SyntaxNode) -> Vec<Span> {
    let declared: Vec<(String, BTreeSet<(String, String)>)> = all(root, "trait_")
        .into_iter()
        .filter_map(|declaration| {
            let name = child(declaration, "identifier").map(text)?;
            Some((name, parameters(declaration).map(|(function, parameter, _)| (function, parameter)).collect()))
        })
        .collect();
    let mut found = Vec::new();
    for block in all(root, "traitImpl") {
        let Some(path) = child(block, "typePath").map(text) else { continue };
        let name = path.split('<').next().unwrap_or_default().rsplit("::").next().unwrap_or_default().to_owned();
        let Some((_, names)) = declared.iter().find(|(declared, _)| *declared == name) else { continue };
        found.extend(
            parameters(block)
                .filter(|(function, parameter, _)| names.contains(&(function.clone(), parameter.clone())))
                .map(|(_, _, span)| span),
        );
    }
    found
}

/// The function, name and pattern of each named parameter below `block`.
fn parameters(block: &SyntaxNode) -> impl Iterator<Item = (String, String, Span)> {
    let mut functions = Vec::new();
    functions_of(block, &mut functions);
    functions.into_iter().flat_map(|function| {
        let name = child(function, "identifier").map(text).unwrap_or_default();
        all(function, "identifierPattern")
            .into_iter()
            .filter_map(move |pattern| {
                let parameter = child(pattern, "identifier").map(text)?;
                Some((name.clone(), parameter, pattern.span))
            })
            .collect::<Vec<_>>()
    })
}

/// The functions below `node`, those with a body and those a trait only declares.
fn functions_of<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "function_" {
        found.push(node);
        return;
    }
    node.children.iter().for_each(|c| functions_of(c, found));
}
