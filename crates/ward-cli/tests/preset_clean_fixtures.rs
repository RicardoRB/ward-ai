//! #1259: the `standard` and `strict` presets report nothing of high or medium confidence on the
//! clean fixture of every matrix row, so a rule that fires on a clean project, or two preset rules
//! no code can satisfy, fails the pull request that adds them instead of the release matrix.
//! Ward's analysis needs no build toolchain, so this runs in plain `cargo test`. Where `ward init`
//! runs without one (Rust, C#, Swift, Python with a `.venv`) the config comes from `ward init --preset
//! <preset> --yes` and every check of its `ward.toml` must pass; the Java, Kotlin and Node projects
//! write the preset selection directly, because their init starts Maven, Gradle or `npm install`.
//!
//! A fixture is the project before `ward init` and the package install. The Node fixtures are
//! therefore completed the way those two steps complete them: init adds the test and mutation
//! tools to every `package.json`, and an install leaves the manifest of each package, whose peer
//! dependencies the unused-dependency rules read (a dependency a package needs as a peer is used).
//! The Java projects get the `hidden-field` options that `ward init` writes for `strict`.
//!
//! A failure names the rule, the preset, the fixture, the file and the line. The author fixes the
//! rule (a `passing` fixture case), fixes the fixture, or lists the contradicting pair in
//! `crates/ward-analysis-engine/resources/rule-conflicts.txt` with one side out of the preset.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

#[path = "support/copy_tree.rs"]
mod copy_tree;
use copy_tree::copy_tree;

const PRESETS: [&str; 2] = ["standard", "strict"];

/// What `ward init` adds to the `devDependencies` of a Node package.
const INIT_DEV_DEPENDENCIES: [&str; 4] = ["vitest", "@vitest/coverage-v8", "@stryker-mutator/core", "@stryker-mutator/vitest-runner"];

/// The peer dependencies of the packages the Node fixtures build on, as their published manifests
/// declare them: an installed package needs its peers, so they are used.
const PEERS: [(&str, &[&str]); 4] = [
    ("@angular/core", &["@angular/compiler", "rxjs"]),
    ("@angular/platform-browser", &["@angular/common", "@angular/core"]),
    ("next", &["react", "react-dom"]),
    ("@nestjs/core", &["@nestjs/platform-express"]),
];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/fixtures")
}

/// A project in a fresh directory, removed when dropped.
struct Project(PathBuf);

impl Project {
    /// The folders laid over one another, later ones over earlier ones.
    fn from_layers(layers: &[PathBuf]) -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-clean-fixture-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        let project = Project(dir);
        for layer in layers {
            copy_tree(layer, &project.0);
        }
        project
    }

    fn write(&self, path: &str, text: &str) {
        let target = self.0.join(path);
        fs::create_dir_all(target.parent().expect("parent")).expect("create");
        fs::write(target, text).expect("write");
    }

    /// Writes the configuration the way a user gets it: `ward init --preset <preset> --yes`, which
    /// writes `ward.toml` (the `ward` and `ward-format` gates among others) and `ward-rules.toml`.
    fn init(&self, preset: &str) {
        ward_analysis_api::domain::best_effort::best_effort("temporary-file-removal-failed", fs::remove_file(self.0.join("ward.toml")));
        ward_analysis_api::domain::best_effort::best_effort("temporary-file-removal-failed", fs::remove_file(self.0.join("ward-rules.toml")));
        let out = Command::new(env!("CARGO_BIN_EXE_ward")).args(["init", "--preset", preset, "--yes"]).current_dir(&self.0).output().expect("run ward init");
        assert!(out.status.success(), "ward init --preset {preset} failed:\n{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }

    /// Writes the bare selection of the preset, for the projects whose `ward init` starts a
    /// build tool or a package install (Maven, Gradle, npm), which no unit test does.
    fn select_directly(&self, preset: &str) {
        self.write("ward.toml", "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n");
        let hidden_field = if preset == "strict" { "\n[rules.java.hidden-field]\nignore-constructor-parameter = true\nignore-setter = true\n" } else { "" };
        self.write("ward-rules.toml", &format!("version = 1\n\n[select]\npreset = \"{preset}\"\n{hidden_field}"));
    }

    /// The findings of the preset that are not of low confidence, as `rule file:line message`.
    fn findings(&self, preset: &str, init: bool) -> Vec<String> {
        if init {
            self.init(preset);
        } else {
            self.select_directly(preset);
        }
        let out = Command::new(env!("CARGO_BIN_EXE_ward")).args(["check", "--format", "json", "--max-findings", "0"]).current_dir(&self.0).output().expect("run ward");
        let stdout = String::from_utf8(out.stdout).expect("utf-8");
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("JSON: {stdout}\n{}", String::from_utf8_lossy(&out.stderr)));
        let checks = report["checks"].as_array().unwrap_or_else(|| panic!("checks: {report}"));
        assert!(!checks.is_empty(), "{preset}: no check ran");
        for check in checks {
            assert_ne!(check["status"].as_str(), Some("EXECUTION_ERROR"), "{preset}: the run did not analyse the project: {}", check["output"]);
        }
        checks
            .iter()
            .flat_map(|check| check["findings"].as_array().into_iter().flatten())
            .filter(|finding| finding["confidence"].as_str() != Some("low"))
            .map(|finding| format!("{} {}:{} {}", finding["rule"].as_str().unwrap_or("?"), finding["file"].as_str().unwrap_or("?"), finding["line"], finding["message"].as_str().unwrap_or("")))
            .collect()
    }

    /// The project after init and an install, for a Node fixture.
    fn install_node(&self) {
        let mut manifests = Vec::new();
        collect_manifests(&self.0, &mut manifests);
        for manifest in manifests {
            let mut json: serde_json::Value = serde_json::from_str(&fs::read_to_string(&manifest).expect("read")).expect("package.json");
            let dev = json.as_object_mut().expect("object").entry("devDependencies").or_insert_with(|| serde_json::json!({}));
            for tool in INIT_DEV_DEPENDENCIES {
                dev.as_object_mut().expect("object").entry(tool).or_insert_with(|| serde_json::json!("1.0.0"));
            }
            fs::write(&manifest, json.to_string()).expect("write");
        }
        for (package, peers) in PEERS {
            let peers: serde_json::Map<String, serde_json::Value> = peers.iter().map(|peer| ((*peer).to_owned(), serde_json::json!("*"))).collect();
            self.write(&format!("node_modules/{package}/package.json"), &serde_json::json!({ "name": package, "peerDependencies": peers }).to_string());
        }
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn collect_manifests(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "node_modules") {
                collect_manifests(&path, found);
            }
        } else if path.file_name().is_some_and(|name| name == "package.json") {
            found.push(path);
        }
    }
}

/// The subfolders of a matrix, one fixture each.
fn fixture_names(matrix: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(fixtures().join(matrix))
        .expect("matrix")
        .map(|entry| entry.expect("entry"))
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().into_string().expect("name"))
        .collect();
    names.sort();
    names
}

/// Runs both presets over the project and returns what they report, naming preset and fixture.
fn problems(fixture: &str, project: &Project, init: bool) -> Vec<String> {
    PRESETS.iter().flat_map(|preset| project.findings(preset, init).into_iter().map(move |finding| format!("{preset} on {fixture}: {finding}"))).collect()
}

fn assert_clean(problems: Vec<String>) {
    assert!(problems.is_empty(), "a preset reports a clean fixture ({}):\n{}", problems.len(), problems.join("\n"));
}

/// `init` runs `ward init` first; the Node, Python and Swift projects skip it, because their init starts
/// `npm`, `uv`, `poetry`, `swift` or `xcodebuild`, which a unit test cannot count on. As many fixtures run
/// at a time as there are cores.
fn single_fixture_matrix(matrix: &str, install: bool, init: bool) -> Vec<String> {
    let check = |name: &str| {
        let project = Project::from_layers(&[fixtures().join(matrix).join(name)]);
        if install {
            project.install_node();
        }
        problems(name, &project, init)
    };
    let names = fixture_names(matrix);
    let mut found = Vec::new();
    for group in names.chunks(thread::available_parallelism().map_or(1, usize::from)) {
        thread::scope(|scope| {
            let running: Vec<_> = group.iter().map(|name| scope.spawn(|| check(name))).collect();
            found.extend(running.into_iter().flat_map(|fixture| fixture.join().expect("a fixture run")));
        });
    }
    found
}

#[test]
fn the_presets_report_nothing_on_the_clean_java_and_kotlin_sources() {
    let java = fixtures().join("java-matrix");
    let layers: [(&str, Vec<&str>); 4] = [("java8", vec!["sources/base"]), ("java17", vec!["sources/base", "sources/java17"]), ("java21", vec!["sources/base", "sources/java17", "sources/java21"]), ("kotlin-basic", vec!["kotlin-basic/sources"])];
    let found = layers
        .iter()
        .flat_map(|(name, folders)| {
            let project = Project::from_layers(&folders.iter().map(|folder| java.join(folder)).collect::<Vec<_>>());
            problems(name, &project, false)
        })
        .collect();
    assert_clean(found);
}

#[test]
fn the_presets_report_nothing_on_the_clean_node_fixtures() {
    assert_clean(single_fixture_matrix("node-matrix", true, false));
}

#[test]
fn the_presets_report_nothing_on_the_clean_python_fixtures() {
    assert_clean(single_fixture_matrix("python-matrix", false, false));
}

#[test]
fn the_presets_report_nothing_on_the_clean_swift_fixtures() {
    assert_clean(single_fixture_matrix("swift-matrix", false, false));
}

#[test]
fn the_presets_report_nothing_on_the_clean_rust_fixture() {
    assert_clean(single_fixture_matrix("rust-matrix", false, true));
}

#[test]
fn the_presets_report_nothing_on_the_clean_csharp_fixture() {
    assert_clean(single_fixture_matrix("csharp-matrix", false, true));
}
