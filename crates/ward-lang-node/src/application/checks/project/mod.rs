//! The factories of the project checks: the dead-code checks that read every file and the
//! manifests of the project at once.

use crate::domain::checks::project::binaries::UnlistedBinaryCheck;
use crate::domain::checks::project::catalog::CatalogCheck;
use crate::domain::checks::project::dependencies::UnusedDependencyCheck;
use crate::domain::checks::project::duplicates::DuplicateExportCheck;
use crate::domain::checks::project::members::UnusedMemberCheck;
use crate::domain::checks::project::peers::OptionalPeerCheck;
use crate::domain::checks::project::unlisted::UnlistedImportCheck;
use crate::domain::checks::project::unresolved::UnresolvedImportCheck;
use crate::domain::checks::project::unused_exports::UnusedExportCheck;
use crate::domain::checks::project::unused_files::UnusedFileCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::ProjectCheck;

const MESSAGE: &str = "message";
const SECTION: &str = "section";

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

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "node-unresolved-import".to_owned(),
            from_message(UnresolvedImportCheck::new),
        ),
        (
            "node-unlisted-import".to_owned(),
            from_message(UnlistedImportCheck::new),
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
