//! The factories of the project checks: the dead-code checks that read every file at once.
//!
//! The checks that read the manifests of the project (`node-unused-dependency`,
//! `node-unlisted-import`, `node-unlisted-binary`, `node-optional-peer`, `node-catalog` and
//! `node-catalog-reference`) are not registered: the engine hands a project check the syntax trees
//! only, not the text of `package.json` and `pnpm-workspace.yaml`.

use crate::domain::checks::project::duplicates::DuplicateExportCheck;
use crate::domain::checks::project::members::UnusedMemberCheck;
use crate::domain::checks::project::unresolved::UnresolvedImportCheck;
use crate::domain::checks::project::unused_exports::UnusedExportCheck;
use crate::domain::checks::project::unused_files::UnusedFileCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::ProjectCheck;

const MESSAGE: &str = "message";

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
