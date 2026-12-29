//! The parameters of a function: their accesses and the sites that mark them as input.

use super::super::syntax::{children, is_token, text, tokens, words};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{
    AccessKind, FlowSite, FlowSiteKind, SyntaxNode, VariableAccess,
};

/// The mark every input parameter carries.
pub const ANY: &str = "#parameter";
const NOT_INPUT: [&str; 4] = ["self", "cls", "request", "response"];
/// Route decorators whose framework converts a parameter to its annotated type before the call.
const ROUTES: [&str; 8] = [
    "@route", "@get", "@post", "@put", "@delete", "@patch", "@head", "@options",
];
/// Types that cannot carry a path, whatever the request holds.
const SAFE_TYPES: [&str; 11] = [
    "UUID", "int", "bool", "float", "Decimal", "date", "datetime", "Enum", "IntEnum", "StrEnum",
    "Flag",
];

/// The accesses and sites of a function's parameters.
#[derive(Clone, Debug, Default)]
pub struct Parameters {
    pub accesses: Vec<VariableAccess>,
    pub sites: Vec<FlowSite>,
}

impl Parameters {
    /// The parameters of `definition`, with the decorators of the function and the enum classes
    /// of the file (a route parameter of such a type is no input).
    pub fn of(
        definition: &SyntaxNode,
        decorators: &[&SyntaxNode],
        enums: &HashSet<String>,
    ) -> Self {
        let found = children(definition, "parameters");
        let Some(first) = found.first() else {
            return Self::default();
        };
        let mut names = Vec::new();
        collect_names(first, &mut names);
        let accesses = names.into_iter().map(access).collect();
        let sites = if definition.kind == "funcdef" {
            parameter_sites(definition, decorators, enums)
        } else {
            Vec::new()
        };
        Self { accesses, sites }
    }
}

fn access(name: &SyntaxNode) -> VariableAccess {
    VariableAccess {
        name: tokens(name)
            .first()
            .map_or_else(String::new, |t| text(t).to_owned()).into(),
        kind: AccessKind::Parameter,
        span: name.span,
        declaration: name.span,
    }
}

fn collect_names<'t>(node: &'t SyntaxNode, names: &mut Vec<&'t SyntaxNode>) {
    if node.kind == "test" || node.kind == "namedexpr_test" {
        return;
    }
    if node.kind == "name" {
        names.push(node);
        return;
    }
    for child in &node.children {
        collect_names(child, names);
    }
}

/// The decorators of a `decorated` node.
#[must_use]
pub fn decorators_of(decorated: &SyntaxNode) -> Vec<&SyntaxNode> {
    children(decorated, "decorators")
        .into_iter()
        .flat_map(|list| children(list, "decorator"))
        .collect()
}

fn parameter_sites(
    definition: &SyntaxNode,
    decorators: &[&SyntaxNode],
    enums: &HashSet<String>,
) -> Vec<FlowSite> {
    let marks: Vec<String> = decorators.iter().filter_map(|d| mark(d)).collect();
    let converted = marks.iter().any(|m| ROUTES.contains(&m.as_str()));
    let mut sites = Vec::new();
    for parameters in children(definition, "parameters") {
        for list in children(parameters, "typedargslist") {
            list_sites(list, &marks, converted.then_some(enums), &mut sites);
        }
    }
    sites
}

fn list_sites(
    list: &SyntaxNode,
    marks: &[String],
    converted: Option<&HashSet<String>>,
    sites: &mut Vec<FlowSite>,
) {
    let parts = &list.children;
    for (index, child) in parts.iter().enumerate() {
        if child.kind != "tfpdef" {
            continue;
        }
        let Some(name) = children(child, "name").first().copied() else {
            continue;
        };
        if converted.is_some_and(|enums| is_converted(child, enums)) {
            continue;
        }
        let identifier = super::super::syntax::identifier(name);
        let annotations = annotations_of(&identifier, marks, parts, index);
        if !annotations.is_empty() {
            sites.push(FlowSite {
                kind: FlowSiteKind::Parameter,
                name: identifier.into(),
                qualifier: Default::default(),
                receiver_type: None,
                annotations: annotations.into(),
                arguments: Default::default(),
                span: name.span,
            });
        }
    }
}

fn annotations_of(
    identifier: &str,
    marks: &[String],
    parts: &[SyntaxNode],
    index: usize,
) -> Vec<String> {
    let mut annotations = Vec::new();
    if !NOT_INPUT.contains(&identifier) {
        annotations.push(ANY.to_owned());
        annotations.extend(marks.iter().cloned());
        annotations.extend(default_call(parts, index));
    }
    annotations
}

fn default_call(parts: &[SyntaxNode], index: usize) -> Option<String> {
    if index + 2 >= parts.len() || !is_token(&parts[index + 1], "=") {
        return None;
    }
    called_name(&parts[index + 2])
}

fn mark(decorator: &SyntaxNode) -> Option<String> {
    called_name(decorator.children.get(1)?).map(|name| format!("@{name}"))
}

fn called_name(expression: &SyntaxNode) -> Option<String> {
    let mut written = String::new();
    for token in tokens(expression) {
        if text(token) == "(" {
            break;
        }
        written.push_str(text(token));
    }
    let mut chars = written.chars();
    let starts = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if !starts || !chars.all(|c| word(c) || c == '.') {
        return None;
    }
    Some(written.rsplit('.').next().unwrap_or("").to_owned())
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether every type the annotation names (`T`, `m.T`, `Optional[T]`, `T | None`) cannot carry a path.
fn is_converted(parameter: &SyntaxNode, enums: &HashSet<String>) -> bool {
    let all = words(parameter);
    let Some(colon) = all.iter().position(|word| word == ":") else {
        return false;
    };
    let mut names: Vec<&str> = Vec::new();
    let mut after_dot = false;
    for word in annotated(&all[colon + 1..]).iter().map(String::as_str) {
        match word {
            "." => after_dot = true,
            "[" | "]" | "|" | "," => after_dot = false,
            _ if after_dot => {
                after_dot = false;
                names.pop();
                names.push(word);
            }
            _ => names.push(word),
        }
    }
    names.retain(|name| !matches!(*name, "Optional" | "Union" | "None"));
    !names.is_empty()
        && names
            .iter()
            .all(|name| SAFE_TYPES.contains(name) || enums.contains(*name))
}

/// The first argument of `Annotated[...]` (also `typing.Annotated`), or the words as they are.
fn annotated(words: &[String]) -> &[String] {
    let Some(at) = words.iter().position(|word| word == "Annotated") else {
        return words;
    };
    if words.get(at + 1).is_none_or(|word| word != "[") {
        return words;
    }
    let inner = &words[at + 2..];
    let mut depth = 0;
    for (index, word) in inner.iter().enumerate() {
        match word.as_str() {
            "[" | "(" => depth += 1,
            "]" | ")" if depth > 0 => depth -= 1,
            "," | "]" if depth == 0 => return &inner[..index],
            _ => {}
        }
    }
    inner
}
