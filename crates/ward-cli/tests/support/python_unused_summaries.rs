//! The unused function and attribute rules of Python after an edit: whether a definition is used
//! depends on what the summaries of other files say (the names that literals give to loaders, the
//! bases of classes, the instances a module binds, the modules that exist).
use crate::edited_project::{Edit, Project};
use crate::ward_run::{parse_report, run_check_with};

/// A step: its name, one edit of a file that holds no finding, and the findings after it, each
/// as `file rule name`.
type Step = (&'static str, Edit, &'static [&'static str]);

const CONFIGURATION: [(&str, &str); 2] = [
    ("ward.toml", "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.py\"]\n"),
    ("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"python.unused-function\", \"python.unused-attribute\"]\n"),
];

const SETTINGS: &str = "class Settings:\n    pass\n";
const TUNE: &str = "from app.settings import Settings\n\n\ndef main(config: Settings):\n    config.verbose = True\n";
const TUNED: &[&str] = &["app/use.py unused-attribute verbose"];

fn started(files: &[(&str, &str)]) -> Project {
    let project = Project::new(files);
    for (path, text) in CONFIGURATION {
        project.write(path, text);
    }
    project
}

/// The findings of a warm run, which must be those of a cold run, as sorted `file rule name`.
fn checked(project: &Project, step: &str) -> Vec<String> {
    let (warm, _) = project.check();
    assert_eq!(warm, project.cold().check().0, "{step}: warm and cold differ");
    let mut found: Vec<String> = warm.iter().map(|finding| short(finding)).collect();
    found.sort();
    found
}

fn short(finding: &str) -> String {
    let finding: serde_json::Value = serde_json::from_str(finding).expect("finding");
    let text = |key: &str| finding[key].as_str().unwrap_or_else(|| panic!("{key}: {finding}")).to_owned();
    let rule = text("rule").replace("ward:python/", "");
    let name = text("message").split('\'').nth(1).unwrap_or_default().to_owned();
    format!("{} {rule} {name}", text("file"))
}

fn edited(edit: &Edit) -> &'static str {
    match edit {
        Edit::Write(path, _) | Edit::Prepend(path, _) | Edit::Remove(path) | Edit::Rename(path, _) => path,
    }
}

/// Runs the steps from a project whose findings are `base`.
fn sequence(files: &[(&str, &str)], base: &[&str], steps: Vec<Step>) {
    let project = started(files);
    let mut before = base;
    assert_eq!(checked(&project, "base"), base, "base");
    for (name, edit, expected) in steps {
        let path = edited(&edit);
        assert!(before.iter().chain(expected).all(|finding| !finding.starts_with(&format!("{path} "))), "{name}: the edit is in a file with a finding");
        project.apply(&edit);
        assert_eq!(checked(&project, name), expected, "{name}");
        before = expected;
    }
}

#[test]
fn a_literal_in_another_file_that_names_a_function_or_an_attribute_uses_it() {
    const JOB: &str = "app/jobs.py unused-function nightly";
    const QUEUE: &str = "app/worker.py unused-attribute queue_name";
    let files = [
        ("app/__init__.py", ""),
        ("app/jobs.py", "def nightly():\n    return 0\n"),
        ("app/worker.py", "class Worker:\n    def __init__(self):\n        self.queue_name = None\n"),
        ("app/schedule.py", "SCHEDULE = []\n"),
        ("app/required.py", "REQUIRED = []\n"),
    ];
    sequence(
        &files,
        &[JOB, QUEUE],
        vec![
            ("a loader path names the function", Edit::Write("app/schedule.py", "SCHEDULE = [\"app.jobs.nightly\"]\n"), &[QUEUE]),
            ("the loader path is removed", Edit::Write("app/schedule.py", "SCHEDULE = []\n"), &[JOB, QUEUE]),
            ("a literal names the attribute", Edit::Write("app/required.py", "REQUIRED = [\"queue_name\"]\n"), &[JOB]),
            ("the literal is removed", Edit::Write("app/required.py", "REQUIRED = []\n"), &[JOB, QUEUE]),
            ("getattr reads the attribute", Edit::Write("app/required.py", "def main(worker):\n    return getattr(worker, \"queue_name\")\n"), &[JOB]),
            ("getattr is removed", Edit::Write("app/required.py", "REQUIRED = []\n"), &[JOB, QUEUE]),
        ],
    );
}

#[test]
fn a_library_base_given_to_the_owner_in_another_file_hides_its_attribute() {
    const FROM_LIBRARY: &str = "from pydantic_settings import BaseSettings\n\n\nclass Settings(BaseSettings):\n    pass\n";
    let files = [("app/__init__.py", ""), ("app/settings.py", SETTINGS), ("app/use.py", TUNE)];
    sequence(
        &files,
        TUNED,
        vec![
            ("the class gains a library base", Edit::Write("app/settings.py", FROM_LIBRARY), &[]),
            ("the class loses it", Edit::Write("app/settings.py", SETTINGS), TUNED),
        ],
    );
}

#[test]
fn a_library_base_of_a_middle_class_in_a_third_file_hides_the_attribute() {
    const COMMON: &str = "class Common:\n    pass\n";
    const FROM_LIBRARY: &str = "from pydantic_settings import BaseSettings\n\n\nclass Common(BaseSettings):\n    pass\n";
    let files = [
        ("app/__init__.py", ""),
        ("app/common.py", COMMON),
        ("app/settings.py", "from app.common import Common\n\n\nclass Settings(Common):\n    pass\n"),
        ("app/use.py", TUNE),
    ];
    sequence(
        &files,
        TUNED,
        vec![
            ("the middle class gains a library base", Edit::Write("app/common.py", FROM_LIBRARY), &[]),
            ("the middle class loses it", Edit::Write("app/common.py", COMMON), TUNED),
        ],
    );
}

#[test]
fn an_imported_instance_of_a_library_class_owns_the_attributes_set_on_it() {
    const OF_PROJECT: &str = "from configparser import ConfigParser\n\nfrom app.settings import Settings\n\ncurrent = Settings()\n";
    const OF_LIBRARY: &str = "from configparser import ConfigParser\n\nfrom app.settings import Settings\n\ncurrent = ConfigParser()\n";
    const SESSION: &[&str] = &["app/use.py unused-attribute session"];
    let files = [
        ("app/__init__.py", ""),
        ("app/settings.py", SETTINGS),
        ("app/state.py", OF_PROJECT),
        ("app/use.py", "from app.state import current\n\n\ndef main():\n    current.session = 1\n"),
    ];
    sequence(
        &files,
        SESSION,
        vec![
            ("the instance becomes a library one", Edit::Write("app/state.py", OF_LIBRARY), &[]),
            ("the instance is the project's again", Edit::Write("app/state.py", OF_PROJECT), SESSION),
        ],
    );
}

#[test]
fn an_attribute_of_an_imported_name_is_reported_while_the_project_has_that_module_or_instance() {
    const FLAG: &[&str] = &["app/use.py unused-attribute flag"];
    let files = [
        ("app/__init__.py", ""),
        ("app/settings.py", SETTINGS),
        ("app/use.py", "from app import state\n\n\ndef main():\n    state.flag = 1\n"),
    ];
    sequence(
        &files,
        &[],
        vec![
            ("the module is added", Edit::Write("app/state.py", "ready = False\n"), FLAG),
            ("the module is removed", Edit::Remove("app/state.py"), &[]),
            ("the package binds an instance of that name", Edit::Write("app/__init__.py", "from app.settings import Settings\n\nstate = Settings()\n"), FLAG),
            ("the instance is removed", Edit::Write("app/__init__.py", ""), &[]),
        ],
    );
}

#[test]
fn a_method_of_the_owner_in_another_file_that_reads_its_dictionary_uses_the_attribute() {
    const DUMPING: &str = "class Settings:\n    def dump(self):\n        return dict(self.__dict__)\n";
    let files = [("app/__init__.py", ""), ("app/settings.py", SETTINGS), ("app/use.py", TUNE)];
    sequence(
        &files,
        TUNED,
        vec![
            ("a method reads the dictionary", Edit::Write("app/settings.py", DUMPING), &[]),
            ("the method is removed", Edit::Write("app/settings.py", SETTINGS), TUNED),
        ],
    );
}

#[test]
fn a_method_of_a_base_in_a_third_file_that_reads_the_dictionary_uses_the_attribute() {
    const COMMON: &str = "class Common:\n    pass\n";
    const DUMPING: &str = "class Common:\n    def dump(self):\n        return vars(self)\n";
    let files = [
        ("app/__init__.py", ""),
        ("app/common.py", COMMON),
        ("app/settings.py", "from app.common import Common\n\n\nclass Settings(Common):\n    pass\n"),
        ("app/use.py", TUNE),
    ];
    sequence(
        &files,
        TUNED,
        vec![
            ("the base reads the dictionary", Edit::Write("app/common.py", DUMPING), &[]),
            ("the base reads nothing", Edit::Write("app/common.py", COMMON), TUNED),
        ],
    );
}

#[test]
fn a_third_file_that_reads_the_attributes_of_an_imported_instance_uses_them() {
    const SESSION: &[&str] = &["app/use.py unused-attribute session"];
    const QUIET: &str = "REPORT = None\n";
    let files = [
        ("app/__init__.py", ""),
        ("app/settings.py", SETTINGS),
        ("app/state.py", "from app.settings import Settings\n\ncurrent = Settings()\n"),
        ("app/use.py", "from app.state import current\n\n\ndef main():\n    current.session = 1\n"),
        ("app/report.py", QUIET),
    ];
    sequence(
        &files,
        SESSION,
        vec![
            ("vars reads the instance", Edit::Write("app/report.py", "from app.state import current\n\nREPORT = vars(current)\n"), &[]),
            ("vars is removed", Edit::Write("app/report.py", QUIET), SESSION),
        ],
    );
}

#[test]
fn the_class_of_a_holder_in_another_file_decides_the_attribute_stored_below_it() {
    const OWN: &str = "class Own:\n    pass\n";
    const OF_LIBRARY: &str = "from pydantic_settings import BaseSettings\n\n\nclass Own(BaseSettings):\n    pass\n";
    const NEVER: &[&str] = &["app/use.py unused-attribute never"];
    const JOB: &str = "from app.own import Own\n\n\nclass Job:\n    def __init__(self):\n        self.own = Own()\n\n    def run(self):\n        self.own.never = 1\n";
    let files = [("app/__init__.py", ""), ("app/own.py", OWN), ("app/use.py", JOB)];
    sequence(
        &files,
        NEVER,
        vec![
            ("the class is gone", Edit::Write("app/own.py", "READY = False\n"), &[]),
            ("the class is back", Edit::Write("app/own.py", OWN), NEVER),
            ("the class gains a library base", Edit::Write("app/own.py", OF_LIBRARY), &[]),
            ("the class loses it", Edit::Write("app/own.py", OWN), NEVER),
        ],
    );
}

#[test]
fn a_string_in_a_third_file_that_spells_the_attribute_on_self_uses_it() {
    const QUIET: &str = "QUERY = None\n";
    let files = [("app/__init__.py", ""), ("app/settings.py", SETTINGS), ("app/use.py", TUNE), ("app/query.py", QUIET)];
    sequence(
        &files,
        TUNED,
        vec![
            ("a query spells the attribute", Edit::Write("app/query.py", "QUERY = \"level > self.verbose\"\n"), &[]),
            ("the query is removed", Edit::Write("app/query.py", QUIET), TUNED),
        ],
    );
}

/// A comment moves every place in its file and changes none of what other files read.
#[test]
fn a_comment_in_another_file_changes_no_unused_finding() {
    const FOUND: &[&str] = &["app/use.py unused-attribute verbose", "app/worker.py unused-function orphan"];
    let files = [
        ("app/__init__.py", ""),
        ("app/settings.py", SETTINGS),
        ("app/use.py", TUNE),
        ("app/worker.py", "def orphan():\n    return 0\n"),
        ("app/schedule.py", "SCHEDULE = []\n"),
    ];
    sequence(
        &files,
        FOUND,
        vec![
            ("a comment above the class", Edit::Prepend("app/settings.py", "# Settings of the service.\n"), FOUND),
            ("a comment that spells the unused names", Edit::Prepend("app/schedule.py", "# \"app.worker.orphan\" sets \"verbose\"\n"), FOUND),
        ],
    );
}

/// The findings of `--path path` of a warm run of the whole project, which must be those of a cold run.
fn checked_path(project: &Project, path: &str, step: &str) -> Vec<String> {
    let report = |project: &Project| {
        let (stdout, stderr) = run_check_with(&project.0, &[], &["--profile", "default", "--path", path]);
        let report = parse_report(&stdout, &stderr);
        let findings = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}"));
        let mut found: Vec<String> = findings.iter().map(|finding| short(&finding.to_string())).collect();
        found.sort();
        found
    };
    let warm = report(project);
    assert_eq!(warm, report(&project.cold()), "{step}: warm and cold differ for --path {path}");
    warm
}

#[test]
fn a_read_or_a_call_of_a_compiled_module_uses_an_attribute_and_a_function_of_a_python_file() {
    const HELPER: &str = "app/worker.py unused-function helper";
    const OFFSETS: &str = "app/worker.py unused-attribute _offsets";
    const BOTH: &[&str] = &[OFFSETS, HELPER];
    const SILENT: &str = "# parser._offsets and helper()\ncdef int helper = 0\ntext = 'x._offsets'\n\ndef scan(parser):\n    parser._offsets = 1\n    parser._offsets += 1\n";
    const READS: &str = "from app.worker cimport helper\n\ncdef scan(parser):\n    return parser._offsets[0]\n";
    let files = [
        ("app/__init__.py", ""),
        ("app/worker.py", "class Parser:\n    def __init__(self):\n        self._offsets = []\n\n\ndef helper():\n    return 0\n"),
        ("app/native.pyx", SILENT),
    ];
    let project = started(&files);
    assert_eq!(checked(&project, "base"), BOTH);
    let steps: Vec<(&str, Edit, &[&str])> = vec![
        ("the compiled module reads and imports", Edit::Write("app/native.pyx", READS), &[]),
        ("the reads are removed", Edit::Write("app/native.pyx", SILENT), BOTH),
        ("a declaration file is added", Edit::Write("app/native.pxd", "from app.worker cimport helper\n"), &[OFFSETS]),
        ("it is deleted", Edit::Remove("app/native.pxd"), BOTH),
        ("a file that reads is added", Edit::Write("app/reader.pyx", READS), &[]),
        ("it is renamed to another dialect file", Edit::Rename("app/reader.pyx", "app/reader.pxd"), &[]),
        ("it is renamed out of the dialect", Edit::Rename("app/reader.pxd", "app/reader.bak"), BOTH),
        ("it is renamed back", Edit::Rename("app/reader.bak", "app/reader.pyx"), &[]),
        ("the reader is emptied", Edit::Write("app/reader.pyx", "include \"parts.pxi\"\n"), BOTH),
        ("an include file reads", Edit::Write("app/parts.pxi", "from app.worker import *\nhook = helper\nvalue = getattr(parser, \"_offsets\", None)\n"), &[]),
        ("the include file stops reading", Edit::Write("app/parts.pxi", SILENT), BOTH),
        ("the include file is deleted", Edit::Remove("app/parts.pxi"), BOTH),
        ("the reader reads again", Edit::Write("app/reader.pyx", READS), &[]),
        ("an exclude leaves the reader out", Edit::Write("ward-rules.toml", "version = 1\n\n[exclude]\npaths = [\"app/reader.pyx\"]\n\n[select]\npreset = \"none\"\ninclude = [\"python.unused-function\", \"python.unused-attribute\"]\n"), BOTH),
    ];
    for (name, edit, expected) in steps {
        project.apply(&edit);
        assert_eq!(checked(&project, name), expected, "{name}");
        assert_eq!(checked_path(&project, "app/worker.py", name), expected, "{name}");
    }
}
