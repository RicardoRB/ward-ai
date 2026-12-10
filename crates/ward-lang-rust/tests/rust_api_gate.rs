//! The `api-compat` gate over the Cargo crates of an in-memory repository (tag `v1.0.0`) and
//! working tree: the root crate and the members a workspace lists, with `crates/*` as each crate.

use std::collections::BTreeMap;
use std::path::Path;
use ward_analysis_api::domain::api::{ApiSurfaceError, ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::SourceUnit;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::api::RustApiSurfaceReader;
use ward_native_gates::application::api_compat::ApiCompatGate;
use ward_native_gates::domain::api_compat::{
    ApiCompatOptions, ApiSurfaces, RevisionFiles, RevisionReadError, RevisionSnapshot, WorkingFiles,
};
use ward_native_gates::domain::gate::{GateOutcome, Status};

#[derive(Clone, Default)]
struct Files(BTreeMap<String, String>);

impl Files {
    fn listed(&self, directory: &str) -> Vec<String> {
        let prefix = if directory.is_empty() { String::new() } else { format!("{directory}/") };
        self.0.keys().filter_map(|n| n.strip_prefix(&prefix)).map(str::to_owned).collect()
    }
}

impl RevisionSnapshot for Files {
    fn read(&self, path: &str) -> Result<Option<String>, RevisionReadError> {
        Ok(self.0.get(path).cloned())
    }

    fn files(&self, directory: &str) -> Vec<String> {
        self.listed(directory)
    }
}

struct Repository(Files);

impl RevisionFiles for Repository {
    fn resolve(&self, _: &Path, revision: &str) -> Option<String> {
        (revision == "HEAD" || revision == "refs/tags/v1.0.0").then(|| revision.to_owned())
    }

    fn tags_reachable_from(&self, _: &Path, _: &str) -> Vec<String> {
        vec!["v1.0.0".to_owned()]
    }

    fn tags_at(&self, _: &Path, _: &str) -> Vec<String> {
        Vec::new()
    }

    fn is_shallow(&self, _: &Path) -> bool {
        false
    }

    fn open(&self, _: &Path, _: &str) -> Box<dyn RevisionSnapshot> {
        Box::new(self.0.clone())
    }
}

impl WorkingFiles for Files {
    fn files(&self, _: &Path, directory: &str) -> Vec<String> {
        self.listed(directory)
    }

    fn read(&self, _: &Path, path: &str) -> Option<String> {
        self.0.get(path).cloned()
    }
}

struct RustSurfaces;

impl ApiSurfaces for RustSurfaces {
    fn read(&self, _: &Path, units: &[SourceUnit]) -> Result<Vec<ApiType>, ApiSurfaceError> {
        RustApiSurfaceReader.read(units, &RustFrontend, &|_| false)
    }
}

fn files(entries: &[(&str, &str)]) -> Files {
    Files(entries.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect())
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
