//! `namespace-does-not-match-folder`: the one namespace of a file is not the root namespace of
//! the project followed by the folders of the file below the project, joined by dots. The rule
//! reads nothing when the project or its root namespace is unknown, when the file declares no
//! namespace or more than one (nested or beside each other), when the file is not below the
//! project folder, or when a folder is not a valid identifier. Case differences are not reported.

use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};
use super::Own;

/// The rules of this module that build their own check, by name.
pub(super) const OWN_RULES: &[(&str, Own)] = &[
    ("namespace-does-not-match-folder", |message| Box::new(NamespaceFolder { message })),
];

/// The check, reporting `message` at the name of the namespace.
pub(super) struct NamespaceFolder {
    pub message: String,
}

impl RuleCheck for NamespaceFolder {
    /// Without the project nothing is decided.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&["compilation_unit"], &[FactKind::Type])
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let Some(project) = types.project() else { return Vec::new() };
        let Some(root_namespace) = project.root_namespace.as_deref() else { return Vec::new() };
        let mut declared = Vec::new();
        namespaces(root, &mut declared);
        let [name] = declared.as_slice() else { return Vec::new() };
        let Some(folders) = folders(unit.path(), &project.directory) else { return Vec::new() };
        let expected = std::iter::once(root_namespace.to_owned()).chain(folders).collect::<Vec<_>>().join(".");
        if text(name).eq_ignore_ascii_case(&expected) {
            return Vec::new();
        }
        vec![RuleMatch::at(name.span, self.message.clone())]
    }
}

/// The names of the namespace declarations of the tree, at any depth.
fn namespaces<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if matches!(node.kind.as_str(), "namespace_declaration" | "file_scoped_namespace_declaration") {
        found.extend(child(node, "qualified_identifier"));
    }
    node.children.iter().for_each(|c| namespaces(c, found));
}

/// The folders of `path` below `directory`, when every one is made of identifier characters.
fn folders(path: &str, directory: &str) -> Option<Vec<String>> {
    let below = if directory.is_empty() { path } else { path.strip_prefix(directory)?.strip_prefix('/')? };
    let mut parts: Vec<&str> = below.split('/').collect();
    parts.pop()?;
    let valid = |part: &&str| part.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && part.chars().all(|c| c.is_alphanumeric() || c == '_');
    parts.iter().all(valid).then(|| parts.into_iter().map(str::to_owned).collect())
}
