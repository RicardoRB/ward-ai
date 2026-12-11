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

const CALLEES: [&str; 4] = ["import", "require", "require.resolve", "import.meta.resolve"];
const TEMPLATE: &str = "templateStringLiteral";
const ATOM: &str = "templateStringAtom";
const CHARACTER: &str = "TemplateStringAtom";
const PLACEHOLDER: &str = "TemplateStringStartExpression";

/// A relative template literal: the text before its first placeholder and the text after its last.
struct Template {
    prefix: String,
    suffix: String,
}

/// The project files that the computed references of `tree`, written in `from`, can load.
#[must_use]
pub fn loadable(tree: &SyntaxNode, from: &str, paths: &BTreeSet<String>) -> BTreeSet<String> {
    let mut templates = Vec::new();
    collect(tree, &mut templates);
    templates
        .iter()
        .flat_map(|template| matching(template, from, paths))
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
    use ward_analysis_api::domain::port::LanguageFrontend;
    use ward_frontend::infrastructure::typescript::TypeScriptFrontend;

    fn loaded(source: &str) -> Vec<String> {
        let unit = SourceUnit::new("run/main.ts", AnalysisLanguage::TypeScript, source).expect("unit");
        let tree = TypeScriptFrontend.parse(&unit).tree;
        let paths: BTreeSet<String> = ["run/a.ts", "run/b.js", "run/data.json", "run/sub/c.ts", "other/d.ts"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        loadable(&tree, "run/main.ts", &paths).into_iter().collect()
    }

    #[test]
    fn a_computed_relative_reference_loads_the_files_of_its_folder() {
        assert_eq!(loaded("load(import.meta.resolve(`./${name}`));"), ["run/a.ts", "run/b.js"]);
        assert_eq!(loaded("import(`./${name}.js`);"), ["run/b.js"]);
        assert_eq!(loaded("require(`./sub/${name}`);"), ["run/sub/c.ts"]);
    }

    #[test]
    fn a_template_that_is_not_a_relative_module_reference_loads_nothing() {
        assert!(loaded("log(`./${name}`);").is_empty());
        assert!(loaded("import(`pkg/${name}`);").is_empty());
        assert!(loaded("import(`./a.ts`);").is_empty());
        assert!(loaded("import(`${root}/a.ts`);").is_empty());
    }
}
