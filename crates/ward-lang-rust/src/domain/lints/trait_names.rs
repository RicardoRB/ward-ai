//! A one-letter parameter of a trait implementation that the trait of the file names so: another name would disagree
//! with the declaration.
use super::declared_paths::Declared;
use crate::domain::trees::{all, child, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The parameter patterns of the file's implementations that keep a name of their trait.
pub fn trait_parameter_names(root: &SyntaxNode) -> Vec<Span> {
    let traits = Declared::of(root, &["trait_"], &["traitImpl"]);
    let mut blocks = Vec::new();
    implementations(root, &mut blocks);
    let mut found = Vec::new();
    for block in blocks {
        let Some(path) = child(block, "typePath").map(text) else { continue };
        let Some(declaration) = traits.resolve(path.split('<').next().unwrap_or_default(), block.span) else {
            continue;
        };
        let names: BTreeSet<(String, String)> =
            parameters(declaration).map(|(function, parameter, _)| (function, parameter)).collect();
        found.extend(
            parameters(block)
                .filter(|(function, parameter, _)| names.contains(&(function.clone(), parameter.clone())))
                .map(|(_, _, span)| span),
        );
    }
    found
}

fn implementations<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "traitImpl" {
        found.push(node);
    }
    node.children.iter().for_each(|c| implementations(c, found));
}

/// The function, name and pattern of each named parameter of the signatures below `block`.
fn parameters(block: &SyntaxNode) -> impl Iterator<Item = (String, String, Span)> {
    let mut functions = Vec::new();
    functions_of(block, &mut functions);
    functions.into_iter().flat_map(|function| {
        let name = child(function, "identifier").map(text).unwrap_or_default();
        child(function, "functionParameters")
            .map(|declared| all(declared, "identifierPattern"))
            .unwrap_or_default()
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
