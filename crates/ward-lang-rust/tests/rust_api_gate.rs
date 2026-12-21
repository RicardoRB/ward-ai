//! The `api-compat` gate over the Cargo crates of an in-memory repository (tag `v1.0.0`) and
//! working tree: the root crate and the members a workspace lists, with `crates/*` as each crate.

use std::path::Path;
use ward_analysis_api::domain::api::{ApiSurfaceError, ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::SourceUnit;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::api::RustApiSurfaceReader;
use ward_native_gates::application::api_compat::ApiCompatGate;
use ward_native_gates::domain::api_compat::{ApiCompatOptions, ApiSurfaces};
use ward_native_gates::domain::gate::{GateOutcome, Status};

#[path = "../../ward-native-gates/tests/support/memory_repository.rs"]
mod memory_repository;

use memory_repository::{Repository, files};

struct RustSurfaces;

impl ApiSurfaces for RustSurfaces {
    fn read(&self, _: &Path, units: &[SourceUnit]) -> Result<Vec<ApiType>, ApiSurfaceError> {
        RustApiSurfaceReader.read(units, &RustFrontend, &|_| false)
    }
}

fn run(baseline: &[(&str, &str)], working: &[(&str, &str)]) -> GateOutcome {
    let repository = Repository(files(baseline));
    let working = files(working);
    ApiCompatGate {
        name: "api-compat".to_owned(),
        options: ApiCompatOptions::default(),
        revisions: &repository,
        working: &working,
        surfaces: &RustSurfaces,
        csharp: false,
    }
    .execute(Path::new("/project"))
}

const WORKSPACE: (&str, &str) = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
const MEMBER: (&str, &str) = ("crates/core/Cargo.toml", "[package]\nname = \"core\"\n");
const LIB: &str = "crates/core/src/lib.rs";

#[test]
fn a_removed_function_of_a_workspace_member_fails() {
    let baseline = [WORKSPACE, MEMBER, (LIB, "pub fn start() {}\npub fn stop() {}\n")];
    let outcome = run(&baseline, &[WORKSPACE, MEMBER, (LIB, "pub fn start() {}\n")]);
    assert_eq!(outcome.status, Status::Failed, "{}", outcome.summary);
    let finding = &outcome.findings[0];
    assert_eq!(finding.rule, "api-compat:member-removed");
    assert!(finding.message.contains("core.<top-level>#stop"), "{}", finding.message);
}

#[test]
fn binaries_and_build_scripts_of_a_root_crate_are_not_api() {
    let manifest = ("Cargo.toml", "[package]\nname = \"app\"\n");
    let lib = ("src/lib.rs", "pub struct Door;\n");
    let baseline = [manifest, lib, ("src/main.rs", "pub fn main() {}"), ("build.rs", "pub fn main() {}")];
    let outcome = run(&baseline, &[manifest, lib]);
    assert_eq!(outcome.status, Status::Passed, "{}", outcome.summary);
    assert!(outcome.summary.contains("1 API types"), "{}", outcome.summary);
}
