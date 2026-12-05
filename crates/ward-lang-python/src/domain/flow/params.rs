//! The parameters of a function: their accesses and the sites that mark them as input.

use super::super::syntax::{children, is_token, text, tokens};
use ward_analysis_api::domain::ir::{
    AccessKind, FlowSite, FlowSiteKind, SyntaxNode, VariableAccess,
};

/// The mark every input parameter carries.
pub const ANY: &str = "#parameter";
const NOT_INPUT: [&str; 4] = ["self", "cls", "request", "response"];

/// The accesses and sites of a function's parameters.
#[derive(Clone, Debug, Default)]
pub struct Parameters {
    pub accesses: Vec<VariableAccess>,
    pub sites: Vec<FlowSite>,
}

impl Parameters {
    /// The parameters of `definition`, with the decorators of the function.
    pub fn of(definition: &SyntaxNode, decorators: &[&SyntaxNode]) -> Self {
        let found = children(definition, "parameters");
        let Some(first) = found.first() else {
            return Self::default();
        };
        let mut names = Vec::new();
        collect_names(first, &mut names);
        let accesses = names.into_iter().map(access).collect();
        let sites = if definition.kind == "funcdef" {
            parameter_sites(definition, decorators)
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
            .map_or_else(String::new, |t| text(t).to_owned()),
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

fn parameter_sites(definition: &SyntaxNode, decorators: &[&SyntaxNode]) -> Vec<FlowSite> {
    let marks: Vec<String> = decorators.iter().filter_map(|d| mark(d)).collect();
    let mut sites = Vec::new();
    for parameters in children(definition, "parameters") {
        for list in children(parameters, "typedargslist") {
            list_sites(list, &marks, &mut sites);
        }
    }
    sites
}

fn list_sites(list: &SyntaxNode, marks: &[String], sites: &mut Vec<FlowSite>) {
    let parts = &list.children;
    for (index, child) in parts.iter().enumerate() {
        if child.kind != "tfpdef" {
            continue;
        }
        let Some(name) = children(child, "name").first().copied() else {
            continue;
        };
        let identifier = super::super::syntax::identifier(name);
        let annotations = annotations_of(&identifier, marks, parts, index);
        if !annotations.is_empty() {
            sites.push(FlowSite {
                kind: FlowSiteKind::Parameter,
                name: identifier,
                qualifier: String::new(),
                receiver_type: None,
                annotations,
                arguments: Vec::new(),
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
