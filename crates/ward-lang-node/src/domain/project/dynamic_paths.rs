//! The files that a module reference with a computed name can load: `import(`./${name}.js`)`,
//! `require(`./plugins/${name}`)` or `import.meta.resolve(`./${name}`)`. Like the bundlers that turn
//! such a reference into a glob, a relative template that starts with a folder and ends with an
//! optional suffix names every file of that folder with the suffix, so none of them is unused.
//!
//! shortcut: the folder is the one of the written prefix, without its sub-folders; upgrade by
//! matching a `**` when the prefix holds a placeholder before its last slash.

use super::entries::{SOURCE_EXTENSIONS, resolve_from};
use super::paths::parent;
use crate::domain::syntax::{leaf_text, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const CALLEES: [&str; 6] =
    ["import", "import.defer", "import.source", "require", "require.resolve", "import.meta.resolve"];
const TEMPLATE: &str = "templateStringLiteral";
const ATOM: &str = "templateStringAtom";
const CHARACTER: &str = "TemplateStringAtom";
const PLACEHOLDER: &str = "TemplateStringStartExpression";

/// A relative template literal: the text before its first placeholder and the text after its last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    /// The text before the first placeholder.
    pub prefix: String,
    /// The text after the last placeholder.
    pub suffix: String,
}

/// The relative templates of the computed references of `tree`.
#[must_use]
pub fn templates(tree: &SyntaxNode) -> Vec<Template> {
    let mut templates = Vec::new();
    collect(tree, &mut templates);
    templates
}

/// The project files that the computed references `templates`, written in `from`, can load.
#[must_use]
pub fn loadable(templates: &[Template], from: &str, paths: &BTreeSet<String>) -> BTreeSet<String> {
    templates.iter().flat_map(|template| matching(template, from, paths)).collect()
}

fn collect(node: &SyntaxNode, found: &mut Vec<Template>) {
    if let [callee, arguments] = node.children.as_slice()
        && node.kind == "singleExpression"
        && arguments.kind == "arguments"
        && CALLEES.contains(&text(callee).as_str())
    {
        found.extend(templates_of(arguments));
    }
    node.children.iter().for_each(|child| collect(child, found));
}

/// The relative templates with a placeholder under `node`.
fn templates_of(node: &SyntaxNode) -> Vec<Template> {
    if node.kind == TEMPLATE {
        return template(node).into_iter().collect();
    }
    node.children.iter().flat_map(templates_of).collect()
}

fn template(node: &SyntaxNode) -> Option<Template> {
    let (mut prefix, mut suffix, mut placeholder) = (String::new(), String::new(), false);
    for atom in node.children.iter().filter(|child| child.kind == ATOM) {
        let Some(first) = atom.children.first() else { continue };
        if first.kind == PLACEHOLDER {
            placeholder = true;
            suffix.clear();
        } else if first.kind == CHARACTER {
            let target = if placeholder { &mut suffix } else { &mut prefix };
            target.push_str(leaf_text(first));
        }
    }
    (placeholder && (prefix.starts_with("./") || prefix.starts_with("../")))
        .then_some(Template { prefix, suffix })
}

/// The source files of the template's folder whose names start and end as the template does.
fn matching(template: &Template, from: &str, paths: &BTreeSet<String>) -> Vec<String> {
    let (folder, start) = template.prefix.rsplit_once('/').unwrap_or((".", &template.prefix));
    let folder = resolve_from(parent(from), folder);
    paths
        .iter()
        .filter(|path| parent(path) == folder && is_source(path))
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            name.starts_with(start) && name.ends_with(&template.suffix)
        })
        .cloned()
        .collect()
}

fn is_source(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| SOURCE_EXTENSIONS.contains(&extension))
}
