//! `assembly-attribute-missing`: the assembly lacks an attribute that describes it to other tools:
//! `CLSCompliant`, `ComVisible`, `AssemblyVersion` or `NeutralResourcesLanguage` (the last only for
//! a project with `.resx` resources). The project says which ones neither a source file nor the
//! build writes, and which file carries the finding: the `AssemblyInfo.cs` of the project, else its
//! first source file in path order (the finding is at the first `[assembly: ...]` attribute of
//! that file, else at its start). A project whose build settings are not known gives nothing.

use crate::domain::syntax::child;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};
use super::Own;

/// The rules of this module that build their own check, by name.
pub(super) const OWN_RULES: &[(&str, Own)] = &[
    ("assembly-attribute-missing", |message| Box::new(AssemblyAttributes { message })),
];

/// The check, reporting `message` followed by the missing attributes.
pub(super) struct AssemblyAttributes {
    pub message: String,
}

impl RuleCheck for AssemblyAttributes {
    /// Without the project nothing is decided.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&["compilation_unit"], &[FactKind::Type])
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let Some(project) = types.project().filter(|project| !project.assembly_gaps.is_empty()) else { return Vec::new() };
        let at = first_attribute(root).unwrap_or(root);
        vec![RuleMatch::at(at.span, format!("{}: {}", self.message, project.assembly_gaps.join(", ")))]
    }
}

fn first_attribute(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "global_attribute_section" && child(node, "global_attribute_target_specifier").is_some_and(|t| crate::domain::syntax::text(t) == "assembly:") {
        return Some(node);
    }
    node.children.iter().find_map(first_attribute)
}
