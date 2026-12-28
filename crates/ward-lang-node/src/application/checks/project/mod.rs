//! The factories of the project checks: the dead-code checks that read every file and the
//! manifests of the project at once.

use crate::domain::checks::project::binaries::UnlistedBinaryCheck;
use crate::domain::checks::project::catalog::CatalogCheck;
use crate::domain::checks::project::cycles::ImportCycleCheck;
use crate::domain::checks::project::dependencies::UnusedDependencyCheck;
use crate::domain::checks::project::duplicates::DuplicateExportCheck;
use crate::domain::checks::project::env_vars::UndeclaredEnvVarCheck;
use crate::domain::checks::project::members::UnusedMemberCheck;
use crate::domain::checks::project::ns_exports::NamespaceExportCheck;
use crate::domain::checks::project::peers::OptionalPeerCheck;
use crate::domain::checks::project::tagged_imports::{ImportTag, TaggedImportCheck};
use crate::domain::checks::project::tagged_uses::TaggedUseCheck;
use crate::domain::checks::project::unresolved_names::UnresolvedNameCheck;
use crate::domain::checks::project::unlisted::UnlistedImportCheck;
use crate::domain::checks::project::unresolved::UnresolvedImportCheck;
use crate::domain::checks::project::unused_exports::UnusedExportCheck;
use crate::domain::checks::project::unused_files::UnusedFileCheck;
use crate::domain::project::version_range::lowest;
use std::collections::BTreeMap;
use crate::domain::checks::project::framework::FrameworkNodeCheck;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody, forbidden_node};
use ward_analysis_engine::domain::check::ProjectCheck;

const MESSAGE: &str = "message";
const SECTION: &str = "section";
const FRAMEWORK: &str = "framework";
const TAG: &str = "tag";
const SKIP_ROOT_LAYOUT: &str = "skip-root-layout";
const SOURCES: &str = "sources";
/// The lowest version of the framework under which the advice holds.
const FRAMEWORK_VERSION: &str = "framework-version";

/// A factory of a project check built from its message alone.
fn from_message<C: ProjectCheck + 'static>(
    build: impl Fn(String) -> C + Send + Sync + 'static,
) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Project(Box::new(build(
            body.required(MESSAGE)?,
        ))))
    })
}

/// A `forbidden-node` rule whose advice holds only in the packages that declare the dependency
/// `framework` of its body.
fn framework_forbidden_node() -> CheckFactory {
    CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let mut rest = body.clone();
        let framework = rest
            .take_string(FRAMEWORK)
            .ok_or_else(|| BodyError::Invalid(format!("{FRAMEWORK} is required")))?;
        let skip_root_layout = rest.take_flag(SKIP_ROOT_LAYOUT);
        let version = rest.take_string(FRAMEWORK_VERSION).map(|text| lowest(&text).ok_or_else(|| BodyError::Invalid(format!("{FRAMEWORK_VERSION} is not a version: {text}")))).transpose()?;
        let inner = forbidden_node(&rest, table.clone())?;
        // `sources` selects the files by their path, which the summary of a file does not know
        let reads_path = rest.take_string(SOURCES).is_some_and(|sources| !sources.eq_ignore_ascii_case("all"));
        let check = FrameworkNodeCheck::new(framework, Box::new(inner), skip_root_layout).needing(version);
        Ok(BuiltCheck::Project(Box::new(check.reading_paths(reads_path))))
    })
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "node-unresolved-import".to_owned(),
            from_message(UnresolvedImportCheck::new),
        ),
        (
            "node-import-cycle".to_owned(),
            from_message(ImportCycleCheck::new),
        ),
        (
            "node-unlisted-import".to_owned(),
            from_message(UnlistedImportCheck::new),
        ),
        (
            "node-undeclared-env-var".to_owned(),
            from_message(UndeclaredEnvVarCheck::new),
        ),
        (
            "node-unused-dependency".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Project(Box::new(UnusedDependencyCheck::new(
                    body.required(MESSAGE)?,
                    body.required(SECTION)?,
                ))))
            }),
        ),
        ("node-framework-forbidden-node".to_owned(), framework_forbidden_node()),
        (
            "node-optional-peer".to_owned(),
            from_message(OptionalPeerCheck::new),
        ),
        (
            "node-catalog".to_owned(),
            from_message(|message| CatalogCheck::new(message, false)),
        ),
        (
            "node-catalog-reference".to_owned(),
            from_message(|message| CatalogCheck::new(message, true)),
        ),
        (
            "node-unlisted-binary".to_owned(),
            from_message(UnlistedBinaryCheck::new),
        ),
        (
            "node-unused-file".to_owned(),
            from_message(UnusedFileCheck::new),
        ),
        (
            "node-unused-export".to_owned(),
            from_message(|message| UnusedExportCheck::new(message, false)),
        ),
        (
            "node-unused-type".to_owned(),
            from_message(|message| UnusedExportCheck::new(message, true)),
        ),
        (
            "node-unused-namespace-export".to_owned(),
            from_message(|message| NamespaceExportCheck::new(message, false)),
        ),
        (
            "node-unused-namespace-type".to_owned(),
            from_message(|message| NamespaceExportCheck::new(message, true)),
        ),
        (
            "node-unresolved-import-name".to_owned(),
            from_message(UnresolvedNameCheck::new),
        ),
        (
            "node-deprecated-import".to_owned(),
            from_message(|message| TaggedImportCheck::new(message, ImportTag::Deprecated)),
        ),
        (
            "node-private-import".to_owned(),
            from_message(|message| TaggedImportCheck::new(message, ImportTag::Visibility)),
        ),
        (
            "node-tagged-use".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Project(Box::new(TaggedUseCheck::new(body.required(MESSAGE)?, body.required(TAG)?))))
            }),
        ),
        (
            "node-duplicate-export".to_owned(),
            from_message(DuplicateExportCheck::new),
        ),
        (
            "node-unused-enum-member".to_owned(),
            from_message(|message| UnusedMemberCheck::new(message, "enum".to_owned())),
        ),
        (
            "node-unused-namespace-member".to_owned(),
            from_message(|message| UnusedMemberCheck::new(message, "namespace".to_owned())),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the factories of this family ask for, all in one body.
    const BODY: &str = "message = \"{value}\"\nsection = \"dependencies\"\ntag = \"deprecated\"\n";
    /// The framework check accepts no key that it does not read.
    const FRAMEWORK_BODY: &str = "message = \"m\"\nframework = \"next\"\nkinds = [\"jsxElementName\"]\n";
    const FRAMEWORK_CHECK: &str = "node-framework-forbidden-node";

    fn built(name: &str, body: &str) -> Box<dyn ProjectCheck> {
        let body = RuleBody::parse(body).expect("body");
        match checks()[name].create_with(&body, &ward_analysis_engine::domain::check::ModifierTable::none()) {
            Ok(BuiltCheck::Project(check)) => check,
            _ => panic!("{name} is no project check"),
        }
    }

    #[test]
    fn every_project_check_reads_summaries_and_no_trees() {
        for name in checks().keys() {
            let body = if name == FRAMEWORK_CHECK { FRAMEWORK_BODY } else { BODY };
            assert!(built(name, body).summaries().is_some(), "{name} asks for the trees of the project");
        }
    }

    #[test]
    fn a_framework_rule_that_selects_files_by_path_reads_the_trees() {
        for (sources, summarized) in [("all", true), ("test", false), ("app", false)] {
            let check = built(FRAMEWORK_CHECK, &format!("{FRAMEWORK_BODY}sources = \"{sources}\"\n"));
            assert_eq!(check.summaries().is_some(), summarized, "{sources}");
        }
    }
}
