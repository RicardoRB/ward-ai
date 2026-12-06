//! The type references, type parameters and imports of one Rust file, read from its syntax.

use crate::domain::trees::{child, children, leaf, name, text};
use regex::{NoExpand, Regex};
use ward_analysis_api::domain::api::{ApiTypeParameter, ApiTypeRef};
use ward_analysis_api::domain::ir::SyntaxNode;

const VARIABLE: &str = "$";

/// Turns the type nodes of one file into references; a type variable's key is `$index`.
#[derive(Debug, Clone)]
pub(super) struct TypeRefs<'a> {
    source: &'a str,
    variables: Vec<String>,
}

impl<'a> TypeRefs<'a> {
    pub(super) const fn new(source: &'a str) -> Self {
        Self { source, variables: Vec::new() }
    }

    /// The references that also treat `more` as type variables.
    pub(super) fn with(&self, more: Vec<String>) -> Self {
        Self { source: self.source, variables: [self.variables.clone(), more].concat() }
    }

    /// The source text of `node`, each run of white space as one space.
    pub(super) fn text(&self, node: &SyntaxNode) -> String {
        let written = node.span.byte_range(self.source).map_or("", |range| &self.source[range]);
        written.split(is_space).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
    }

    /// The reference for the type written in `node`.
    pub(super) fn of(&self, node: &SyntaxNode) -> ApiTypeRef {
        self.reference(&self.text(node))
    }

    /// The reference for a type written as `text`.
    pub(super) fn reference(&self, text: &str) -> ApiTypeRef {
        let mut key = without_spaces_at_symbols(text);
        for (index, variable) in self.variables.iter().enumerate() {
            if let Ok(pattern) = Regex::new(&format!(r"\b{}\b", regex::escape(variable))) {
                key = pattern.replace_all(&key, NoExpand(&format!("{VARIABLE}{index}"))).into_owned();
            }
        }
        let erasure = text.find('<').map_or(text, |at| &text[..at]);
        ApiTypeRef { text: text.to_owned(), key, erasure: erasure.to_owned(), nullable: false }
    }
}

/// The white space of Java's `\s`.
const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// Java's `\w`: ASCII letters, digits and `_`.
const fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The text without the white space next to a symbol, as `(?<=\W)\s+|\s+(?=\W)` removes it.
fn without_spaces_at_symbols(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    chars
        .iter()
        .enumerate()
        .filter(|&(at, &c)| {
            let before = at > 0 && !is_word(chars[at - 1]);
            let after = chars.get(at + 1).is_some_and(|&next| !is_word(next));
            !(is_space(c) && (before || after))
        })
        .map(|(_, &c)| c)
        .collect()
}

fn type_params(generics: Option<&SyntaxNode>) -> Vec<&SyntaxNode> {
    generics.map_or_else(Vec::new, |node| {
        children(node, "genericParam").filter_map(|param| child(param, "typeParam")).collect()
    })
}

/// The names of the type parameters of a `genericParams` node; lifetimes and constants are left out.
pub(super) fn variables(generics: Option<&SyntaxNode>) -> Vec<String> {
    type_params(generics).into_iter().map(identifier).collect()
}

/// The type parameters of a `genericParams` node with their bounds.
pub(super) fn parameters(refs: &TypeRefs<'_>, generics: Option<&SyntaxNode>) -> Vec<ApiTypeParameter> {
    type_params(generics)
        .into_iter()
        .map(|param| ApiTypeParameter {
            name: identifier(param),
            bounds: child(param, "typeParamBounds")
                .map_or_else(Vec::new, |bounds| children(bounds, "typeParamBound").map(|b| refs.of(b)).collect()),
            variance: String::new(),
        })
        .collect()
}

/// The name of the `identifier` child of `node`.
pub(super) fn identifier(node: &SyntaxNode) -> String {
    child(node, "identifier").map(name).unwrap_or_default()
}

/// A path that a `use` imports, and the name it is visible under.
pub(super) struct Imported {
    pub path: Vec<String>,
    pub alias: String,
}

/// The imports of a `useDeclaration`, one path and name each.
pub(super) fn imports(declaration: &SyntaxNode) -> Vec<Imported> {
    let mut found = Vec::new();
    if let Some(tree) = child(declaration, "useTree") {
        expand(tree, &[], &mut found);
    }
    found
}

fn expand(tree: &SyntaxNode, prefix: &[String], found: &mut Vec<Imported>) {
    let mut path = prefix.to_vec();
    if let Some(simple) = child(tree, "simplePath") {
        path.extend(children(simple, "simplePathSegment").map(text));
    }
    let inner: Vec<&SyntaxNode> = children(tree, "useTree").collect();
    if leaf(tree, "'{'").is_some() && !inner.is_empty() {
        inner.into_iter().for_each(|nested| expand(nested, &path, found));
    } else if !path.is_empty() {
        found.push(imported(tree, path));
    }
}

fn imported(tree: &SyntaxNode, mut path: Vec<String>) -> Imported {
    if path.len() > 1 && path.last().is_some_and(|last| last == "self") {
        path.pop();
    }
    let alias = match (leaf(tree, "'as'"), child(tree, "identifier")) {
        (Some(_), Some(alias)) => name(alias),
        _ => path.last().cloned().unwrap_or_default(),
    };
    Imported { path, alias }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_drop_spaces_at_symbols_and_number_the_variables() {
        let refs = TypeRefs::new("").with(vec!["T".to_owned()]);
        let found = refs.reference("Vec<T> + Send");
        assert_eq!((found.key.as_str(), found.erasure.as_str()), ("Vec<$0>+Send", "Vec"));
        assert_eq!(refs.reference("dyn Fn(T) -> Tx").key, "dyn Fn($0)->Tx");
    }
}
