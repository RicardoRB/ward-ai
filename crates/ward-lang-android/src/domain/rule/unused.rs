//! The unused-resources check, a fact about the whole project.
use super::references::ResourceReferences;
use super::resources::{Definition, definitions};
use crate::domain::syntax;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{ProjectCheck, RuleCheck};
use ward_analysis_engine::domain::rule::{ProjectMatch, RuleMatch};

/// Finds a resource that nothing refers to: a string, color, dimension, style or other value of a
/// `values` file, or a layout, menu, drawable, color, navigation or XML file under `res`, that no
/// XML file names with `@type/name` and no Java or Kotlin file names as `R.type.name`. Limits: a
/// resource read only through `Resources.getIdentifier` or a generated class other than view
/// binding is reported; the library resources of other modules are not known.
pub struct UnusedResourcesCheck;

impl RuleCheck for UnusedResourcesCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }
}

impl ProjectCheck for UnusedResourcesCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let mut references = ResourceReferences::default();
        for tree in trees.values() {
            if is_android(tree) {
                references.add_xml(tree);
            } else {
                references.add_code(tree);
            }
        }
        let mut found: Vec<ProjectMatch> = trees
            .iter()
            .filter(|(_, tree)| is_android(tree))
            .flat_map(|(path, tree)| {
                definitions(path, tree)
                    .into_iter()
                    .filter(|definition| !references.uses(&definition.key))
                    .map(|definition| matched(path, &definition))
            })
            .collect();
        found.sort_by_key(|item| (item.path.clone(), item.span.map(|span| (span.start_line(), span.start_column()))));
        found
    }
}

fn matched(path: &str, definition: &Definition<'_>) -> ProjectMatch {
    ProjectMatch {
        path: path.to_owned(),
        span: Some(definition.node.span),
        message: format!("Unused resource {}/{}: nothing refers to it.", definition.key.kind, definition.key.name),
    }
}

/// Whether a tree is an XML file of the Android language, not a Java or Kotlin file.
fn is_android(root: &SyntaxNode) -> bool {
    root.kind == syntax::ELEMENT || root.kind == syntax::DOCUMENT
}
