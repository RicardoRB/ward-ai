//! A parser that crashes on a file while the project is indexed fails the check for that file, the
//! other files are analysed, and nothing made without the file is read by a run that has it.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};
use ward_cli::application::analysis::{AnalysisGate, RuleConfigurationFiles, SourceUnits};
use ward_cli::domain::config::AnalysisSettings;
use ward_cli::domain::gate::{GateResult, QualityGate};
use ward_cli::domain::partial::Focus;
use ward_cli::domain::project::{BuildTool, Framework, Language, Project};
use ward_cli::infrastructure::analysis::{FileSystemRuleConfigurations, FileSystemSourceUnits, bundled_toolkit};
use ward_cli::infrastructure::process::ProcessCommandExecutor;

/// A project of one language: a file the parser crashes on, one that calls into it, and one that
/// stands alone and is edited.
struct Sample {
    language: &'static str,
    kind: Language,
    tool: BuildTool,
    files: [(&'static str, &'static str); 3],
}

const PYTHON: Sample = Sample {
    language: "python",
    kind: Language::Python,
    tool: BuildTool::Pip,
    files: [
        ("app/odd.py", "def clean(value):\n    return \"name\"\n"),
        ("app/main.py", "from flask import request\n\nfrom app.odd import clean\n\n\ndef run(cursor):\n    cursor.execute(\"SELECT \" + clean(request.args.get(\"name\")))\n"),
        ("app/other.py", "def evaluate(value):\n    eval(value)\n"),
    ],
};

const SWIFT: Sample = Sample {
    language: "swift",
    kind: Language::Swift,
    tool: BuildTool::SwiftPm,
    files: [
        ("Sources/App/Odd.swift", "struct Odd {\n    static func name() -> String? { nil }\n}\n"),
        ("Sources/App/Main.swift", "func run() {\n    let value = Odd.name()\n    print(value!)\n}\n"),
        ("Sources/App/Other.swift", "func other(_ value: String?) {\n    print(value!)\n}\n"),
    ],
};

/// Crashes on the first `crashes` parses of the file whose path ends with `odd`.
struct Faulty {
    inner: Arc<dyn LanguageFrontend>,
    odd: &'static str,
    crashes: usize,
    parses: Arc<AtomicUsize>,
}

impl LanguageFrontend for Faulty {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        if unit.path() == self.odd && self.parses.fetch_add(1, Ordering::SeqCst) < self.crashes {
            std::panic::panic_any("injected");
        }
        self.inner.parse(unit)
    }
}

/// A directory of one test, removed when it ends.
struct Directory(PathBuf);

impl Directory {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn project(sample: &Sample) -> Directory {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let name = format!("ward-parse-faults-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst));
    let root = Directory(std::env::temp_dir().join(name));
    let rules = format!("version = 1\n\n[select]\npreset = \"strict\"\nlanguages = [\"{}\"]\n", sample.language);
    for (path, text) in sample.files.iter().chain([&("ward-rules.toml", rules.as_str())]) {
        write(root.path(), path, text);
    }
    root
}

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("folders");
    fs::write(file, text).expect("source");
}

/// One check of the project at `root` in which the parser crashes `crashes` times on the odd file;
/// `edited` makes it the check after an edit of that file.
fn check(sample: &Sample, root: &Path, crashes: usize, edited: Option<&str>) -> GateResult {
    let mut toolkit = bundled_toolkit();
    let parses = Arc::new(AtomicUsize::new(0));
    let odd = sample.files[0].0;
    toolkit.frontends = toolkit
        .frontends
        .into_iter()
        .map(|support| {
            let faulty = Faulty { inner: support.shared_frontend(), odd, crashes, parses: Arc::clone(&parses) };
            support.with_frontend(Arc::new(faulty))
        })
        .collect();
    let sources = Rc::new(FileSystemSourceUnits::new(Rc::new(ProcessCommandExecutor))) as Rc<dyn SourceUnits>;
    let configurations = Rc::new(FileSystemRuleConfigurations) as Rc<dyn RuleConfigurationFiles>;
    let focus = edited.map_or(Focus::Project, |path| Focus::Analyse(vec![path.to_owned()]));
    let gate = AnalysisGate::new("ward", AnalysisSettings::default(), &focus, Rc::new(toolkit), (sources, configurations));
    gate.execute(&Project::new(root.to_path_buf(), sample.kind, sample.tool, Framework::None))
}

fn analysed(result: &GateResult) -> (usize, usize) {
    let files = result.files.as_ref().expect("counts");
    (files.analysed, files.from_cache)
}

fn reports_the_odd_file(sample: &Sample, result: &GateResult) -> bool {
    format!("{result:?}").contains(&format!("{}: the unit could not be parsed", sample.files[0].0))
}

fn outcome(result: &GateResult) -> String {
    format!("{:?} {:?}", result.status, result.findings)
}

fn a_file_that_always_crashes_is_parsed_again_and_the_rest_comes_from_the_cache(sample: &Sample) {
    let root = project(sample);
    let first = check(sample, root.path(), usize::MAX, None);
    let second = check(sample, root.path(), usize::MAX, None);
    assert!(reports_the_odd_file(sample, &first), "{first:?}");
    assert!(reports_the_odd_file(sample, &second), "{second:?}");
    assert_eq!(analysed(&first), (3, 0));
    assert_eq!(analysed(&second), (1, 2));
    assert_eq!(outcome(&second), outcome(&first));
    let (path, text) = sample.files[2];
    write(root.path(), path, &format!("\n{text}"));
    let after = check(sample, root.path(), usize::MAX, Some(path));
    assert!(reports_the_odd_file(sample, &after), "{after:?}");
    assert_eq!(analysed(&after), (1, 0));
}

fn a_file_that_crashes_once_leaves_nothing_for_the_next_run(sample: &Sample, edited: Option<&str>) {
    let root = project(sample);
    let first = check(sample, root.path(), 1, edited);
    assert!(reports_the_odd_file(sample, &first), "{first:?}");
    let second = check(sample, root.path(), 0, edited);
    let uncached = check(sample, project(sample).path(), 0, edited);
    assert!(!reports_the_odd_file(sample, &second), "{second:?}");
    assert_eq!(outcome(&second), outcome(&uncached));
}

#[test]
fn a_python_file_that_always_crashes_fails_every_check_and_keeps_the_cache() {
    a_file_that_always_crashes_is_parsed_again_and_the_rest_comes_from_the_cache(&PYTHON);
}

#[test]
fn a_swift_file_that_always_crashes_fails_every_check_and_keeps_the_cache() {
    a_file_that_always_crashes_is_parsed_again_and_the_rest_comes_from_the_cache(&SWIFT);
}

#[test]
fn a_python_file_that_crashes_once_leaves_nothing_behind() {
    a_file_that_crashes_once_leaves_nothing_for_the_next_run(&PYTHON, None);
    a_file_that_crashes_once_leaves_nothing_for_the_next_run(&PYTHON, Some("app/main.py"));
}

#[test]
fn a_swift_file_that_crashes_once_leaves_nothing_behind() {
    a_file_that_crashes_once_leaves_nothing_for_the_next_run(&SWIFT, None);
    a_file_that_crashes_once_leaves_nothing_for_the_next_run(&SWIFT, Some("Sources/App/Main.swift"));
}
