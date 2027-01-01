//! Rules that need the language version of the project report only where the version is reached
//! (#1233): the version comes from the build file nearest to the file, `[target-version]` of
//! `ward-rules.toml` replaces it, and a file whose version nobody declares gets no finding.
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const RULES: &str = "version = 1\n[select]\npreset = \"none\"\ninclude = [\"python.deprecated-import\", \"python.custom-type-var-for-self\", \"csharp.static-anonymous-function\"]\n";
const OLD_IMPORT: &str = "from typing import List\n";

struct Project(PathBuf);

impl Project {
    fn new(rules: &str) -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-target-version-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        let project = Project(root);
        project.write("ward.toml", "version = 2\n[checks.ward]\nuses = \"ward\"\n");
        project.write("ward-rules.toml", rules);
        project
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, text).expect("write");
    }

    fn report(&self) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_ward")).args(["check", "--gate", "ward", "--max-findings", "0", "--verbose", "--format", "json", "-C"]).arg(&self.0).env("WARD_NO_UPDATE_CHECK", "1").output().expect("ward runs");
        format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn members() -> Project {
    let project = Project::new(RULES);
    project.write("new/pyproject.toml", "[project]\nname = \"n\"\nrequires-python = \">=3.10\"\n");
    project.write("old/pyproject.toml", "[project]\nname = \"o\"\nrequires-python = \">=3.8\"\n");
    for member in ["new", "old", "undeclared"] {
        project.write(&format!("{member}/pkg/mod.py"), OLD_IMPORT);
    }
    project
}

#[test]
fn each_member_is_judged_by_its_own_python_version() {
    let report = members().report();
    assert!(report.contains("new/pkg/mod.py"), "{report}");
    assert!(!report.contains("old/pkg/mod.py"), "{report}");
}

#[test]
fn a_file_without_a_declared_version_gets_no_finding_and_the_run_says_why() {
    let report = members().report();
    assert!(!report.contains("\"file\":\"undeclared/pkg/mod.py\""), "{report}");
    assert!(report.contains("event=target-version-unknown rule=ward:python/deprecated-import language=python file=undeclared/pkg/mod.py"), "{report}");
}

#[test]
fn the_target_version_table_replaces_the_detected_version() {
    let project = Project::new(&format!("{RULES}[target-version]\npython = \"3.9\"\n"));
    project.write("old/pyproject.toml", "[project]\nrequires-python = \">=3.8\"\n");
    project.write("old/pkg/mod.py", OLD_IMPORT);
    project.write("undeclared/mod.py", OLD_IMPORT);
    let report = project.report();
    assert!(report.contains("old/pkg/mod.py") && report.contains("undeclared/mod.py"), "{report}");
    let below = Project::new(&format!("{RULES}[target-version]\npython = \"3.8\"\n"));
    below.write("new/pyproject.toml", "[project]\nrequires-python = \">=3.12\"\n");
    below.write("new/mod.py", OLD_IMPORT);
    assert!(!below.report().contains("new/mod.py"), "the table wins over a higher declared version");
}

#[test]
fn the_static_lambda_rule_needs_csharp_9() {
    let lambda = "using System;\nclass C {\n  void M() {\n    Func<int, int> f = x => x + 1;\n  }\n}\n";
    let project = Project::new(RULES);
    project.write("modern/Modern.csproj", "<Project><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup></Project>");
    project.write("legacy/Legacy.csproj", "<Project><PropertyGroup><TargetFramework>netcoreapp3.1</TargetFramework></PropertyGroup></Project>");
    project.write("modern/C.cs", lambda);
    project.write("legacy/C.cs", lambda);
    let report = project.report();
    assert!(report.contains("modern/C.cs"), "{report}");
    assert!(!report.contains("legacy/C.cs"), "{report}");
}

#[test]
fn the_static_lambda_rule_reads_the_props_above_the_project_and_is_silent_on_a_computed_version() {
    let lambda = "using System;\nclass C {\n  void M() {\n    Func<int, int> f = x => x + 1;\n  }\n}\n";
    let net8 = |more: &str| format!("<Project><PropertyGroup><TargetFramework>net8.0</TargetFramework>{more}</PropertyGroup></Project>");
    let project = Project::new(RULES);
    project.write("Directory.Build.props", "<Project><PropertyGroup><LangVersion>8.0</LangVersion></PropertyGroup></Project>");
    project.write("pinned/Pinned.csproj", &net8(""));
    project.write("own/Own.csproj", &net8("<LangVersion>12</LangVersion>"));
    project.write("computed/Computed.csproj", &net8("<LangVersion>$(Chosen)</LangVersion>"));
    for member in ["pinned", "own", "computed"] {
        project.write(&format!("{member}/C.cs"), lambda);
    }
    let report = project.report();
    assert!(report.contains("own/C.cs"), "{report}");
    assert!(!report.contains("\"file\":\"pinned/C.cs\""), "{report}");
    assert!(!report.contains("\"file\":\"computed/C.cs\""), "{report}");
}

#[test]
fn a_wrong_target_version_table_is_a_configuration_problem() {
    let project = Project::new(&format!("{RULES}[target-version]\npython = \"newest\"\n"));
    project.write("mod.py", OLD_IMPORT);
    assert!(project.report().contains("[target-version] python: expected a version"));
}

#[test]
fn a_version_test_is_reported_only_when_the_project_reaches_the_version_the_test_names() {
    let project = Project::new("version = 1\n[select]\npreset = \"none\"\ninclude = [\"python.outdated-version-block\"]\n");
    project.write("new/pyproject.toml", "[project]\nname = \"n\"\nrequires-python = \">=3.9\"\n");
    project.write("old/pyproject.toml", "[project]\nname = \"o\"\nrequires-python = \">=3.7\"\n");
    for member in ["new", "old", "undeclared"] {
        project.write(&format!("{member}/pkg/mod.py"), "import sys\nif sys.version_info >= (3, 8):\n    pass\nif sys.version_info < (3, 10):\n    pass\n");
    }
    let report = project.report();
    assert!(report.contains("\"file\":\"new/pkg/mod.py\",\"line\":2"), "3.8 is reached by 3.9: {report}");
    assert!(!report.contains("\"file\":\"new/pkg/mod.py\",\"line\":4"), "3.10 is not reached by 3.9: {report}");
    assert!(!report.contains("\"file\":\"old/pkg/mod.py\""), "{report}");
    assert!(!report.contains("\"file\":\"undeclared/pkg/mod.py\""), "{report}");
}

const TIMEOUT_RULES: &str = "version = 1\n[select]\npreset = \"none\"\ninclude = [\"python.timeout-error-alias\"]\n";
const TIMEOUTS: &str = "import asyncio\nimport socket\ntry:\n    pass\nexcept socket.timeout:\n    pass\ntry:\n    pass\nexcept asyncio.TimeoutError:\n    pass\n";
const SOCKET_LINE: &str = "\"file\":\"mod.py\",\"line\":5";
const ASYNCIO_LINE: &str = "\"file\":\"mod.py\",\"line\":9";

fn requires(python: &str) -> String {
    format!("[project]\nname = \"t\"\nrequires-python = \"{python}\"\n")
}

/// Whether the report holds the socket finding and the asyncio one.
fn aliases_in(report: &str) -> (bool, bool) {
    (report.contains(SOCKET_LINE), report.contains(ASYNCIO_LINE))
}

fn timeouts(pyproject: Option<&str>) -> Project {
    let project = Project::new(TIMEOUT_RULES);
    if let Some(text) = pyproject {
        project.write("pyproject.toml", text);
    }
    project.write("mod.py", TIMEOUTS);
    project
}

#[test]
fn a_timeout_alias_is_reported_only_from_the_version_that_made_it_the_built_in_class() {
    for (minimum, expected) in [(">=3.8", (false, false)), (">=3.10", (true, false)), (">=3.11", (true, true))] {
        let report = timeouts(Some(&requires(minimum))).report();
        assert_eq!(aliases_in(&report), expected, "{minimum}: {report}");
        assert!(!report.contains("\"certainty\":\"low\""), "{report}");
    }
}

#[test]
fn a_timeout_alias_is_not_reported_when_no_version_can_be_read() {
    let dynamic = "[project]\nname = \"t\"\ndynamic = [\"requires-python\"]\n";
    for pyproject in [None, Some(requires("unknown")), Some(dynamic.to_owned())] {
        let report = timeouts(pyproject.as_deref()).report();
        assert_eq!(aliases_in(&report), (false, false), "{pyproject:?}: {report}");
    }
}

#[test]
fn a_changed_minimum_version_is_applied_to_the_cached_findings() {
    let project = timeouts(Some(&requires(">=3.11")));
    assert_eq!(aliases_in(&project.report()), (true, true));
    project.write("pyproject.toml", &requires(">=3.8"));
    let older = project.report();
    assert_eq!(aliases_in(&older), (false, false), "{older}");
    assert!(older.contains("event=ward-gate-cache analyzed=0 cached=1"), "the second run reads the cache: {older}");
    project.write("pyproject.toml", &requires(">=3.11"));
    let again = project.report();
    assert_eq!(aliases_in(&again), (true, true), "{again}");
}
