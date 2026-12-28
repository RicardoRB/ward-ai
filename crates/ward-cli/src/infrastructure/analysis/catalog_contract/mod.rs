//! The contract of the rule catalog under `testdata/catalog` with the bundled rule definitions, the
//! pinned upstream lists and the pinned CWE list, and the format checks of the catalog reader of
//! `rule_reference`. Ported from the Java `RuleCatalogContractTest`, `RuleCatalogReaderTest`,
//! `RuleCatalogRejectionTest`, `CatalogStatusFilesTest`, `CatalogModelTest`, `SecurityCatalogTest`
//! and `UpstreamCoverageTest`.
//!
//! One file for each concern, so a change to one concern touches one file: `planned` (planned
//! rows and their roadmap issues), `implemented` (rule, fixtures and reference of implemented rows),
//! `opt_in` (rules in no preset on purpose), `reader` (the catalog format), `security` (CWE ids and
//! sources), `taint` (the capability of the taint rules), `test_code` (rules that leave test code out) and
//! `upstream` (pinned tool lists and out-of-scope rules).

mod implemented;
mod opt_in;
mod planned;
mod reader;
mod security;
mod taint;
mod test_code;
mod upstream;

use crate::infrastructure::analysis::rule_reference::Status;

fn implemented(status: &Status) -> bool {
    *status == Status::Implemented
}

fn planned(status: &Status) -> bool {
    matches!(status, Status::Planned(_))
}
