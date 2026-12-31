//! The parameters of the functions and constructors of a Kotlin file, as other files call them.

use super::names::imports;
use crate::domain::types::model::CONSTRUCTOR;
use crate::domain::types::scope::qualified;
use crate::domain::types::syntax::{child, children, has_token, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{DeclaredCallable, DeclaredParameter};
use ward_analysis_engine::domain::check::{leaf_text, leaves};

fn name_of(declaration: &SyntaxNode) -> String {
    child(declaration, "identifier").or_else(|| child(declaration, "simpleIdentifier")).map(text).unwrap_or_default()
}

/// Whether a modifier of `parameter` is `word`.
fn has_word(parameter: &SyntaxNode, word: &str) -> bool {
    parameter
        .children
        .iter()
        .filter(|part| matches!(part.kind.as_str(), "modifierList" | "functionModifierList" | "parameterModifier"))
        .flat_map(|part| leaves(part))
        .any(|leaf| leaf_text(leaf) == word)
}

/// The parameter written by `holder`, whose name is in `named`.
pub(crate) fn parameter(holder: &SyntaxNode, named: &SyntaxNode) -> DeclaredParameter {
    DeclaredParameter {
        name: child(named, "simpleIdentifier").map(text).unwrap_or_default(),
        vararg: has_word(holder, "vararg"),
        default: has_token(holder, "="),
    }
}

/// The parameters of a `functionValueParameters` list.
pub(crate) fn value_parameters(list: &SyntaxNode) -> Vec<DeclaredParameter> {
    list.children
        .iter()
        .filter_map(|part| match part.kind.as_str() {
            "functionValueParameter" => Some(parameter(part, child(part, "parameter").unwrap_or(part))),
            "parameter" => Some(parameter(part, part)),
            _ => None,
        })
        .collect()
}

/// Every name written in `tree`, sorted: a call asks only for the callables of names it writes, an
/// import alias included, as the import names the declaration.
pub(in crate::domain::types) fn written_names(tree: &SyntaxNode) -> Vec<String> {
    let words = leaves(tree).into_iter().map(leaf_text).filter(|word| word.starts_with(|first: char| first.is_alphabetic() || matches!(first, '_' | '`')));
    words.collect::<BTreeSet<_>>().into_iter().map(str::to_owned).collect()
}

/// The functions of `tree` that are not private, top-level or members of its top-level classes,
/// and the constructors of those classes.
pub(in crate::domain::types) fn declared_callables(tree: &SyntaxNode) -> Vec<DeclaredCallable> {
    let package = imports(tree).package;
    let mut found = Vec::new();
    top_level(tree, &package, &mut found);
    found
}

fn top_level(node: &SyntaxNode, package: &str, found: &mut Vec<DeclaredCallable>) {
    for part in &node.children {
        match part.kind.as_str() {
            "functionDeclaration" if !has_word(part, "private") => found.push(function(part, package)),
            "classDeclaration" => members(part, &qualified(package, &name_of(part)), found),
            "kotlinFile" | "topLevelObject" | "declaration" => top_level(part, package, found),
            _ => {}
        }
    }
}

fn function(node: &SyntaxNode, holder: &str) -> DeclaredCallable {
    DeclaredCallable {
        holder: holder.to_owned(),
        name: name_of(node),
        extension: node.children.iter().any(|part| text(part) == "."),
        parameters: child(node, "functionValueParameters").map(value_parameters).unwrap_or_default(),
    }
}

/// The constructors and the member functions of the class `node`, whose full name is `holder`.
fn members(node: &SyntaxNode, holder: &str, found: &mut Vec<DeclaredCallable>) {
    let constructor = |parameters| DeclaredCallable { holder: holder.to_owned(), name: CONSTRUCTOR.to_owned(), extension: false, parameters };
    let primary = child(node, "primaryConstructor").and_then(|written| child(written, "classParameters"));
    if let Some(list) = primary {
        found.push(constructor(children(list, "classParameter").into_iter().map(|each| parameter(each, each)).collect()));
    }
    let mut secondary = 0;
    for body in node.children.iter().filter(|part| matches!(part.kind.as_str(), "classBody" | "enumClassBody")) {
        body_members(body, holder, &mut secondary, found);
    }
    if primary.is_none() && secondary == 0 && !has_token(node, "interface") {
        found.push(constructor(Vec::new()));
    }
}

/// The functions and secondary constructors written directly in a class body.
fn body_members(node: &SyntaxNode, holder: &str, secondary: &mut usize, found: &mut Vec<DeclaredCallable>) {
    for part in &node.children {
        match part.kind.as_str() {
            // Another file cannot call a private member; the file of the class reads its own tree.
            "functionDeclaration" if !has_word(part, "private") => found.push(function(part, holder)),
            "secondaryConstructor" => {
                *secondary += 1;
                let mut declared = function(part, holder);
                declared.name = CONSTRUCTOR.to_owned();
                declared.extension = false;
                found.push(declared);
            }
            "classDeclaration" | "objectDeclaration" | "companionObject" | "propertyDeclaration" => {}
            _ => body_members(part, holder, secondary, found),
        }
    }
}
