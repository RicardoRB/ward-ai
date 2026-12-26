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
use std::collections::BTreeMap;
use crate::domain::checks::project::framework::FrameworkNodeCheck;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody, forbidden_node};
use ward_analysis_engine::domain::check::ProjectCheck;

const MESSAGE: &str = "message";
const SECTION: &str = "section";
const FRAMEWORK: &str = "framework";
const TAG: &str = "tag";
const SKIP_ROOT_LAYOUT: &str = "skip-root-layout";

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
        let inner = forbidden_node(&rest, table.clone())?;
        Ok(BuiltCheck::Project(Box::new(FrameworkNodeCheck::new(
            framework,
            Box::new(inner),
            skip_root_layout,
        ))))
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
