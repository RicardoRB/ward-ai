//! The `api-compat` gate over the C# projects of an in-memory repository (tag `v1.0.0`) and
//! working tree: a project is a folder with a `.csproj`, and its `bin` and `obj` folders are build
//! output.

use std::collections::BTreeMap;
use std::path::Path;
use ward_analysis_api::domain::api::{ApiSurfaceError, ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::SourceUnit;
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::domain::api::CSharpApiSurfaceReader;
use ward_native_gates::application::api_compat::ApiCompatGate;
use ward_native_gates::domain::api_compat::{
    ApiCompatOptions, ApiSurfaces, RevisionFiles, RevisionReadError, RevisionSnapshot, WorkingFiles,
};
use ward_native_gates::domain::gate::{GateOutcome, Status};

const CLIENT_PATH: &str = "Lib/Client.cs";
const CLIENT: &str = "namespace P;\npublic class Client\n{\n    public void Close() {}\n    public void Open() {}\n}\n";
const WITHOUT_CLOSE: &str = "namespace P;\npublic class Client\n{\n    public void Open() {}\n}\n";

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

struct CSharpSurfaces;

impl ApiSurfaces for CSharpSurfaces {
    fn read(&self, _: &Path, units: &[SourceUnit]) -> Result<Vec<ApiType>, ApiSurfaceError> {
        CSharpApiSurfaceReader.read(units, &CSharpFrontend, &|_| false)
    }
}

fn files(entries: &[(&str, &str)]) -> Files {
    Files(entries.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect())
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
