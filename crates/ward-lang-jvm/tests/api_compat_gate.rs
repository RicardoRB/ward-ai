//! The `api-compat` gate over an in-memory repository (tag `v1.0.0`) and working tree, and over the
//! multi-module builds of `api-compat-modules`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use ward_analysis_api::domain::api::{ApiSurfaceError, ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::SourceUnit;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::api::{JavaApiSurfaceReader, JdkClasses};
use ward_native_gates::application::api_compat::ApiCompatGate;
use ward_native_gates::domain::api_compat::{
    ApiCompatOptions, ApiSurfaces, RevisionFiles, RevisionReadError, RevisionSnapshot, WorkingFiles,
};
use ward_native_gates::domain::gate::{GateOutcome, Status};

// An absolute path on every platform: Windows needs a drive.
const ROOT: &str = if cfg!(windows) { r"C:\project" } else { "/project" };
const CLIENT_PATH: &str = "src/main/java/p/Client.java";
const BASE: &str = "commit-v1.0.0";
const CLIENT: &str =
    "package p;\npublic class Client {\n  public void close() {}\n  public void open() {}\n}\n";
const WITHOUT_CLOSE: &str = "package p;\npublic class Client {\n  public void open() {}\n}\n";
const BROKEN: &str = "package p;\npublic class Client { void m( }\n";

#[derive(Clone, Default)]
struct Repository {
    refs: BTreeMap<String, String>,
    tags: Vec<String>,
    files: BTreeMap<String, String>,
}

struct Snapshot(BTreeMap<String, String>);

impl RevisionSnapshot for Snapshot {
    fn read(&self, path: &str) -> Result<Option<String>, RevisionReadError> {
        Ok(self.0.get(path).cloned())
    }

    fn files(&self, directory: &str) -> Vec<String> {
        let prefix = if directory.is_empty() {
            String::new()
        } else {
            format!("{directory}/")
        };
        self.0
            .keys()
            .filter_map(|n| n.strip_prefix(&prefix))
            .map(str::to_owned)
            .collect()
    }
}

impl RevisionFiles for Repository {
    fn resolve(&self, _: &Path, revision: &str) -> Option<String> {
        self.refs.get(revision).cloned()
    }

    fn tags_reachable_from(&self, _: &Path, _: &str) -> Vec<String> {
        self.tags.clone()
    }

    fn tags_at(&self, _: &Path, _: &str) -> Vec<String> {
        Vec::new()
    }

    fn is_shallow(&self, _: &Path) -> bool {
        false
    }

    fn open(&self, _: &Path, _: &str) -> Box<dyn RevisionSnapshot> {
        Box::new(Snapshot(self.files.clone()))
    }
}

struct Working(Rc<BTreeMap<String, String>>);

impl WorkingFiles for Working {
    fn files(&self, root: &Path, directory: &str) -> Vec<String> {
        Snapshot((*self.0).clone())
            .files(directory)
            .into_iter()
            .inspect(|_| assert!(root.is_absolute()))
            .collect()
    }

    fn read(&self, _: &Path, path: &str) -> Option<String> {
        self.0.get(path).cloned()
    }
}

struct JavaSurfaces;

impl ApiSurfaces for JavaSurfaces {
    fn read(&self, _: &Path, units: &[SourceUnit]) -> Result<Vec<ApiType>, ApiSurfaceError> {
        let jdk = JdkClasses::bundled();
        JavaApiSurfaceReader.read(units, &JavaFrontend, &|name| jdk.exists(name))
    }
}

struct Fixture {
    repository: Repository,
    working: BTreeMap<String, String>,
}

impl Fixture {
    fn new() -> Self {
        let mut repository = Repository::default();
        repository.refs.insert("HEAD".to_owned(), "head".to_owned());
        repository
            .refs
            .insert("refs/tags/v1.0.0".to_owned(), BASE.to_owned());
        repository.tags.push("v1.0.0".to_owned());
        Self {
            repository,
            working: BTreeMap::new(),
        }
    }

    fn baseline(&mut self, path: &str, text: &str) {
        self.repository
            .files
            .insert(path.to_owned(), text.to_owned());
    }

    fn work(&mut self, path: &str, text: &str) {
        self.working.insert(path.to_owned(), text.to_owned());
    }

    fn run(&self) -> GateOutcome {
        self.run_with(ApiCompatOptions::default(), &self.repository)
    }

    fn run_with(&self, options: ApiCompatOptions, repository: &Repository) -> GateOutcome {
        let working = Working(Rc::new(self.working.clone()));
        let gate = ApiCompatGate {
            name: "api-compat".to_owned(),
            options,
            revisions: repository,
            working: &working,
            surfaces: &JavaSurfaces,
            csharp: false,
        };
        gate.execute(Path::new(ROOT))
    }
}

fn with_client() -> Fixture {
    let mut fixture = Fixture::new();
    fixture.baseline(CLIENT_PATH, CLIENT);
    fixture.work(CLIENT_PATH, CLIENT);
    fixture
}

#[test]
fn an_unchanged_api_passes_and_names_the_baseline_and_the_count() {
    let outcome = with_client().run();
    assert_eq!(outcome.status, Status::Passed);
    assert!(outcome.summary.contains("v1.0.0") && outcome.summary.contains("1 API types"));
    assert!(outcome.findings.is_empty());
}

#[test]
fn a_removed_method_fails_at_the_enclosing_type() {
    let mut fixture = with_client();
    fixture.work(CLIENT_PATH, WITHOUT_CLOSE);
    let outcome = fixture.run();
    assert_eq!(outcome.status, Status::Failed);
    let finding = &outcome.findings[0];
    assert_eq!(finding.rule, "api-compat:member-removed");
    assert!(finding.message.contains("p.Client#close") && finding.message.ends_with("removed"));
    assert_eq!(
        (finding.file.as_deref(), finding.line),
        (Some(CLIENT_PATH), Some(2))
    );
}

#[test]
fn new_uncommitted_sources_and_test_sources_are_not_breaking() {
    let mut fixture = with_client();
    fixture.work(
        "src/main/java/p/Added.java",
        "package p;\npublic class Added {}\n",
    );
    fixture.baseline(
        "src/test/java/p/Helper.java",
        "package p;\npublic class Helper {}\n",
    );
    assert_eq!(fixture.run().status, Status::Passed);
}

#[test]
fn include_limits_the_api() {
    let mut fixture = with_client();
    fixture.baseline(
        "src/main/java/q/Internal.java",
        "package q;\npublic class Internal {}\n",
    );
    let only_p = ApiCompatOptions {
        include: vec!["p".to_owned()],
        ..ApiCompatOptions::default()
    };
    assert_eq!(
        fixture.run_with(only_p, &fixture.repository).status,
        Status::Passed
    );
    assert_eq!(fixture.run().status, Status::Failed);
}

#[test]
fn a_custom_source_directory_at_the_baseline_is_read() {
    let pom = "<project><build><sourceDirectory>lib</sourceDirectory></build></project>";
    let mut fixture = Fixture::new();
    fixture.baseline("pom.xml", pom);
    fixture.baseline("lib/p/Client.java", CLIENT);
    fixture.work("pom.xml", pom);
    fixture.work("lib/p/Client.java", WITHOUT_CLOSE);
    assert_eq!(fixture.run().status, Status::Failed);
}

#[test]
fn an_include_that_matches_nothing_is_an_execution_error() {
    let fixture = with_client();
    let options = ApiCompatOptions {
        include: vec!["p.apii".to_owned()],
        ..ApiCompatOptions::default()
    };
    let outcome = fixture.run_with(options, &fixture.repository);
    assert_eq!(outcome.status, Status::ExecutionError);
    assert!(outcome.summary.contains("p.apii"));
}

#[test]
fn a_module_that_is_not_a_module_is_an_execution_error() {
    let fixture = with_client();
    let options = ApiCompatOptions {
        modules: vec!["core".to_owned()],
        ..ApiCompatOptions::default()
    };
    assert!(
        fixture
            .run_with(options, &fixture.repository)
            .summary
            .contains("'core'")
    );
}

#[test]
fn a_baseline_without_sources_is_an_execution_error() {
    let mut fixture = Fixture::new();
    fixture.work(CLIENT_PATH, CLIENT);
    let outcome = fixture.run();
    assert_eq!(outcome.status, Status::ExecutionError);
    assert!(outcome.summary.contains("no sources") && outcome.summary.contains("v1.0.0"));
}

#[test]
fn an_unparseable_file_names_the_file_and_where() {
    let mut fixture = with_client();
    fixture.baseline(CLIENT_PATH, BROKEN);
    let outcome = fixture.run();
    assert_eq!(outcome.status, Status::ExecutionError);
    assert!(outcome.summary.contains(CLIENT_PATH) && outcome.summary.contains("v1.0.0"));
    let mut fixture = with_client();
    fixture.work(CLIENT_PATH, BROKEN);
    let outcome = fixture.run();
    assert!(outcome.summary.contains(CLIENT_PATH) && outcome.summary.contains("working tree"));
}

#[test]
fn a_missing_baseline_or_head_names_the_cause() {
    let fixture = with_client();
    let mut no_tag = Repository::default();
    no_tag.refs.insert("HEAD".to_owned(), "head".to_owned());
    let outcome = fixture.run_with(ApiCompatOptions::default(), &no_tag);
    assert!(outcome.summary.contains("no release tag") && outcome.summary.contains("'base'"));
    let outcome = fixture.run_with(ApiCompatOptions::default(), &Repository::default());
    assert!(outcome.summary.contains("needs a Git repository"));
    let base = ApiCompatOptions {
        base: Some("main".to_owned()),
        ..ApiCompatOptions::default()
    };
    assert!(fixture.run_with(base, &no_tag).summary.contains("'main'"));
}

fn tree(directory: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, at: &Path, found: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(at).expect("folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, found);
            } else {
                let name = path
                    .strip_prefix(base)
                    .expect("inside")
                    .to_string_lossy()
                    .replace('\\', "/");
                found.insert(name, fs::read_to_string(&path).expect("text"));
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(directory, directory, &mut found);
    found
}

fn modules(build: &str, revision: &str) -> GateOutcome {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/api-compat-modules")
        .join(build);
    let mut fixture = Fixture::new();
    fixture.repository.files = tree(&root.join("baseline"));
    fixture.working = tree(&root.join(revision));
    fixture.run()
}

#[test]
fn a_compatible_multi_module_revision_passes() {
    for build in ["maven", "gradle"] {
        let outcome = modules(build, "compatible");
        assert_eq!(outcome.status, Status::Passed, "{build}");
        assert!(outcome.summary.contains("2 API types"), "{build}");
    }
}

#[test]
fn an_incompatible_multi_module_revision_names_the_module_and_the_method() {
    for build in ["maven", "gradle"] {
        let outcome = modules(build, "incompatible");
        assert_eq!(outcome.status, Status::Failed, "{build}");
        assert_eq!(outcome.findings.len(), 1, "{build}");
        assert!(
            outcome.findings[0]
                .message
                .starts_with("[core] shop.core.Cart#clear"),
            "{build}"
        );
        assert_eq!(
            outcome.findings[0].file.as_deref(),
            Some("core/src/main/java/shop/core/Cart.java")
        );
    }
}
