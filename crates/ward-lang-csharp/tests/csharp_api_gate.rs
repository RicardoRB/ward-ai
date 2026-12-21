//! The `api-compat` gate over the C# projects of an in-memory repository (tag `v1.0.0`) and
//! working tree: a project is a folder with a `.csproj`, and its `bin` and `obj` folders are build
//! output.

use std::path::Path;
use ward_analysis_api::domain::api::{ApiSurfaceError, ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::SourceUnit;
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::domain::api::CSharpApiSurfaceReader;
use ward_native_gates::application::api_compat::ApiCompatGate;
use ward_native_gates::domain::api_compat::{ApiCompatOptions, ApiSurfaces};
use ward_native_gates::domain::gate::{GateOutcome, Status};

#[path = "../../ward-native-gates/tests/support/memory_repository.rs"]
mod memory_repository;

use memory_repository::{Repository, files};

const CLIENT_PATH: &str = "Lib/Client.cs";
const CLIENT: &str = "namespace P;\npublic class Client\n{\n    public void Close() {}\n    public void Open() {}\n}\n";
const WITHOUT_CLOSE: &str = "namespace P;\npublic class Client\n{\n    public void Open() {}\n}\n";

struct CSharpSurfaces;

impl ApiSurfaces for CSharpSurfaces {
    fn read(&self, _: &Path, units: &[SourceUnit]) -> Result<Vec<ApiType>, ApiSurfaceError> {
        CSharpApiSurfaceReader.read(units, &CSharpFrontend, &|_| false)
    }
}

fn run(baseline: &[(&str, &str)], working: &[(&str, &str)], csharp: bool) -> GateOutcome {
    let repository = Repository(files(baseline));
    let working = files(working);
    ApiCompatGate {
        name: "api-compat".to_owned(),
        options: ApiCompatOptions::default(),
        revisions: &repository,
        working: &working,
        surfaces: &CSharpSurfaces,
        csharp,
    }
    .execute(Path::new("/project"))
}

const PROJECT: (&str, &str) = ("Lib/Lib.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />");

#[test]
fn a_removed_method_of_a_csharp_project_fails_at_the_enclosing_type() {
    let outcome = run(&[PROJECT, (CLIENT_PATH, CLIENT)], &[PROJECT, (CLIENT_PATH, WITHOUT_CLOSE)], true);
    assert_eq!(outcome.status, Status::Failed);
    let finding = &outcome.findings[0];
    assert_eq!(finding.rule, "api-compat:member-removed");
    assert!(finding.message.contains("P.Client#Close"), "{}", finding.message);
    assert_eq!((finding.file.as_deref(), finding.line), (Some(CLIENT_PATH), Some(2)));
}

#[test]
fn build_output_and_files_outside_a_project_are_not_read() {
    let generated = ("Lib/obj/Generated.cs", "namespace P; public class Generated {}");
    let loose = ("Tools/Script.cs", "namespace T; public class Script {}");
    let outcome = run(&[PROJECT, (CLIENT_PATH, CLIENT), generated, loose], &[PROJECT, (CLIENT_PATH, CLIENT)], true);
    assert_eq!(outcome.status, Status::Passed, "{}", outcome.summary);
    assert!(outcome.summary.contains("1 API types"), "{}", outcome.summary);
}

#[test]
fn a_project_that_does_not_use_csharp_has_no_csharp_sources() {
    let outcome = run(&[PROJECT, (CLIENT_PATH, CLIENT)], &[PROJECT, (CLIENT_PATH, CLIENT)], false);
    assert_eq!(outcome.status, Status::ExecutionError);
    assert!(outcome.summary.contains("no sources"), "{}", outcome.summary);
}
