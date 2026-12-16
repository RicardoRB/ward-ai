//! Runs a built binary on small projects, to see what a build can leave out: the `init` wizard
//! through a pseudo-terminal, the `ward` gate (twice, so the second run reads the analysis cache),
//! the license gate with the SBOM and the notice, `format`, and `api-compat`. Runs with the binary
//! `WARD_BINARY` names; `WARD_SMOKE=1` selects it.
#![cfg(unix)]
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use ward_compat::process::Env;
use ward_compat::project::Project;
use ward_compat::{testdata, ward_binary};

const PROMPT: Duration = Duration::from_secs(30);
const KEY: Duration = Duration::from_secs(10);
const ARROW_DOWN: &[u8] = &[0x1b, b'[', b'B'];
const FAILED: i32 = 1;
/// The exit code of a command that cannot do its work, as the CLI reports it.
const ERROR: i32 = 2;

fn selected() -> bool {
    ward_compat::selected("WARD_SMOKE").is_some()
}

fn maven_project() -> Project {
    let project = Project::new(&ward_binary().expect("ward_binary"), Env::new()).expect("new");
    project.copy_in(&testdata().join("fixtures/maven-project")).expect("copy_in");
    project
}

fn assert_no_crash(output: &str) {
    for text in ["WARNING:", "unexpected error", "Exception"] {
        assert!(!output.contains(text), "the output holds {text:?}:\n{output}");
    }
}

fn wizard(project: &Project, pty: &ward_compat::pty::Pty, arguments: &[&str]) -> std::process::Child {
    pty.spawn(Command::new(ward_binary().expect("ward_binary")).arg("init").args(arguments).current_dir(project.dir())).expect("spawn")
}

#[test]
fn the_raw_key_menu_toggles_and_cancels_without_diagnostics() {
    if !selected() {
        return;
    }
    let project = maven_project();
    let pty = ward_compat::pty::Pty::open().expect("open");
    let mut child = wizard(&project, &pty, &[]);
    pty.await_output(&mut child, "Choose a preset", PROMPT).expect("await_output");
    pty.write(b"3\n").expect("write");
    pty.await_output(&mut child, "Select agent integrations", PROMPT).expect("await_output");
    pty.write(ARROW_DOWN).expect("write");
    pty.write(b" ").expect("write");
    pty.await_output(&mut child, "[x]", KEY).expect("await_output");
    pty.write(b"q").expect("write");
    pty.await_output(&mut child, "Initialization cancelled by the user.", KEY).expect("await_output");

    assert_eq!(pty.await_exit(&mut child, KEY).expect("await_exit"), ERROR, "{}", pty.output());
    assert_no_crash(&pty.output());
    assert!(!project.path("ward.toml").exists());
}

#[test]
fn the_wizard_completes_every_screen_and_honors_an_unticked_preset_gate() {
    if !selected() {
        return;
    }
    let project = maven_project();
    std::fs::create_dir_all(project.path(".git/hooks")).expect("a hooks folder");
    let pty = ward_compat::pty::Pty::open().expect("open");
    let mut child = wizard(&project, &pty, &[]);
    answer_every_screen_unticking_coverage(&pty, &mut child);
    for shown in ["create     ward.toml", "create     .git/hooks/pre-commit", "Step 1 of 4", "Step 4 of 4", "Enter=1]"] {
        assert!(pty.output().contains(shown), "the review lacks {shown:?}:\n{}", pty.output());
    }
    assert!(!pty.output().contains("\u{1b}[2J"), "the wizard clears the screen");
    pty.write(b"\n").expect("write");
    decline_compatibility_updates_until_exit(&pty, &mut child);

    assert_eq!(child.wait().expect("exit").code(), Some(0), "{}", pty.output());
    assert_no_crash(&pty.output());
    let toml = project.read("ward.toml").expect("read");
    for kept in ["version = 2", "[checks.compile]", "[checks.tests]"] {
        assert!(toml.contains(kept), "ward.toml lacks {kept:?}:\n{toml}");
    }
    assert!(!toml.contains("preset =") && !toml.contains("[checks.coverage]"), "{toml}");
    assert!(project.read(".git/hooks/pre-commit").expect("read").contains("ward-owned: quality-hooks"));
}

fn answer_every_screen_unticking_coverage(pty: &ward_compat::pty::Pty, child: &mut std::process::Child) {
    pty.await_output(child, "Choose a preset", PROMPT).expect("await_output");
    pty.write(b"1\n").expect("write");
    pty.await_output(child, "Select agent integrations", PROMPT).expect("await_output");
    pty.write(b" ").expect("write");
    pty.await_output(child, "> [x] 1) No agent integration", KEY).expect("await_output");
    pty.write(b"\r").expect("write");
    pty.await_output(child, "Select quality gates", PROMPT).expect("await_output");
    for _row in 1..3 {
        pty.write(ARROW_DOWN).expect("write");
    }
    pty.await_output(child, "> [x] 3) coverage", KEY).expect("await_output");
    pty.write(b" ").expect("write");
    pty.await_output(child, "> [ ] 3) coverage", KEY).expect("await_output");
    pty.write(b"\r").expect("write");
    pty.await_output(child, "quality hooks? [y/N]", PROMPT).expect("await_output");
    pty.write(b"y\n").expect("write");
    pty.await_output(child, "Proceed? [Y/n]", PROMPT).expect("await_output");
}

/// Answers "n" to every Maven compatibility prompt until the binary exits.
fn decline_compatibility_updates_until_exit(pty: &ward_compat::pty::Pty, child: &mut std::process::Child) {
    let deadline = std::time::Instant::now() + PROMPT;
    let mut answered = 0;
    while child.try_wait().expect("poll").is_none() {
        assert!(std::time::Instant::now() < deadline, "waiting for init to finish; terminal output so far:\n{}", pty.output());
        let prompts = pty.output().matches("Apply this Maven plugin update?").count();
        while answered < prompts {
            pty.write(b"n\n").expect("write");
            answered += 1;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn declining_the_review_changes_nothing() {
    if !selected() {
        return;
    }
    let project = maven_project();
    let pom = project.read("pom.xml").expect("read");
    let pty = ward_compat::pty::Pty::open().expect("open");
    let mut child = wizard(&project, &pty, &["--integration", "none", "--gate", "tests"]);
    pty.await_output(&mut child, "quality hooks? [y/N]", PROMPT).expect("await_output");
    pty.write(b"n\n").expect("write");
    pty.await_output(&mut child, "Proceed? [Y/n]", PROMPT).expect("await_output");
    assert!(pty.output().contains("create     ward.toml"), "{}", pty.output());
    pty.write(b"n\n").expect("write");
    pty.await_output(&mut child, "No changes made.", KEY).expect("await_output");

    assert_eq!(pty.await_exit(&mut child, KEY).expect("await_exit"), 0, "{}", pty.output());
    assert!(!project.path("ward.toml").exists());
    assert_eq!(project.read("pom.xml").expect("read"), pom);
}

#[test]
fn a_dry_run_prints_the_plan_and_leaves_the_project_unchanged() {
    if !selected() {
        return;
    }
    let project = maven_project();
    let pom = project.read("pom.xml").expect("read");
    let run = project.ward(&["init", "--dry-run", "--preset", "strict", "--integration", "none", "--architecture", "layered"]).expect("ward");
    assert_eq!(run.status, 0, "{}", run.output());
    for shown in ["Ward will make these changes:", "modify     pom.xml"] {
        assert!(run.stdout.contains(shown), "{shown:?}\n{}", run.stdout);
    }
    assert!(!run.output().contains("Exception"));
    assert!(!project.path("ward.toml").exists() && project.read("pom.xml").expect("read") == pom);
}

#[test]
fn the_strict_preset_writes_maven_tools_that_pass_pom_validation() {
    if !selected() {
        return;
    }
    let project = maven_project();
    let run = project.ward(&["init", "--integration", "none", "--preset", "strict"]).expect("ward");
    assert_eq!(run.status, 0, "{}", run.output());
    assert!(!run.output().contains("Exception") && !run.output().contains("unexpected error"), "{}", run.output());
    assert!(project.read("pom.xml").expect("read").contains("<artifactId>pitest-maven</artifactId>"));
}

#[test]
fn a_malformed_pom_is_reported_without_writing_or_crashing() {
    if !selected() {
        return;
    }
    let project = maven_project();
    let broken = project.read("pom.xml").expect("read").replace("<version>1.0.0</version>", "<version>&bad;</version>");
    project.write("pom.xml", &broken).expect("write");
    let run = project.ward(&["init", "--integration", "none", "--gate", "coverage"]).expect("ward");
    assert_eq!(run.status, ERROR, "{}", run.output());
    assert!(!run.output().contains("unexpected error"), "{}", run.output());
    assert_eq!(project.read("pom.xml").expect("read"), broken);
    assert!(!project.path("ward.toml").exists());
}

/// A project in every engine language, each with one finding.
fn gate_sources() -> BTreeMap<&'static str, &'static str> {
    BTreeMap::from([
        ("pom.xml", "<project><modelVersion>4.0.0</modelVersion><groupId>shop</groupId>\n<artifactId>shop</artifactId><version>1</version>\n<dependencies><dependency><groupId>org.example</groupId><artifactId>lib</artifactId>\n<version>[1.0,2.0)</version></dependency></dependencies></project>\n"),
        ("package.json", "{\"name\": \"shop\"}\n"),
        ("src/main/java/shop/domain/Order.java", "package shop.domain;\n\nimport java.util.*;\nimport shop.infrastructure.Store;\n\npublic class Order {\n  List<Store> stores;\n}\n"),
        ("src/main/java/shop/infrastructure/Store.java", "package shop.infrastructure;\n\nimport javax.servlet.http.HttpServletRequest;\nimport shop.domain.Order;\n\npublic class Store {\n  Order order;\n\n  void run(HttpServletRequest request) throws Exception {\n    String cmd = request.getParameter(\"cmd\");\n    Runtime.getRuntime().exec(cmd);\n  }\n}\n"),
        ("web/app.ts", "export const user_name = 1;\n"),
        ("web/legacy.js", "const user_name = 1;\nmodule.exports = user_name;\n"),
        ("tools/report.py", "def BadName():\n    return 1\n"),
        ("Sources/Shop/Shape.swift", "struct bad_shape {}\n"),
        ("app/Main.kt", "fun Bad_name() {}\n"),
    ])
}

const RULES: [&str; 7] = [
    "ward:java/star-import",
    "ward:java/command-injection",
    "ward:typescript/naming",
    "ward:javascript/naming",
    "ward:python/naming",
    "ward:swift/naming",
    "ward:kotlin/function-name",
];

/// Built from two literals, so that no source file holds a token.
fn token() -> String {
    ["ghp_", "aB3dE5gH7jK9mN1pQ3sT5vW7yZ9bD1fH3jL5"].concat()
}

fn gate_ward_toml() -> String {
    let rules = RULES.iter().map(|id| format!("\"{id}\"")).collect::<Vec<_>>().join(", ");
    format!(
        "version = 2\n\n[checks.secrets]\nuses = \"secrets\"\n\n[checks.ward]\nuses = \"ward\"\nrules = [{rules}]\n\n\
         [[checks.ward.layers]]\nfrom = [\"domain\"]\nforbidden = [\"infrastructure\"]\n\n\
         [checks.ward.cycles]\nroots = [\"src/main/java/shop\"]\n\n\
         [checks.coverage]\nuses = \"coverage\"\nminimum = 90\nminimum-branches = 50\nreport = \"coverage/lcov.info\"\n\n\
         [checks.build-policy]\nuses = \"build-policy\"\n"
    )
}

/// The lcov report of the coverage check: half the lines and branches of one file covered.
const LCOV: &str = "TN:\nSF:web/app.ts\nDA:1,1\nDA:2,0\nBRDA:1,0,0,1\nBRDA:1,0,1,0\nBRF:2\nBRH:1\nend_of_record\n";

fn write_gate_project(project: &Project) {
    for (name, text) in gate_sources() {
        project.write(name, text).expect("write");
    }
    project.write("config/app.yml", &format!("token: {}\n", token())).expect("write");
    project.write("ward.toml", &gate_ward_toml()).expect("write");
    // Written last, so that no source file it names is newer than the report.
    project.write("coverage/lcov.info", LCOV).expect("write");
}

/// The report without the run time of each check, which differs between runs.
fn without_durations(json: &str) -> String {
    let mut text = String::new();
    let mut rest = json;
    while let Some(at) = rest.find("\"durationMs\":") {
        let (head, tail) = rest.split_at(at + "\"durationMs\":".len());
        text.push_str(head);
        text.push('0');
        rest = tail.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    text.push_str(rest);
    text
}

#[test]
fn the_ward_gate_reports_every_language_and_repeats_its_output_from_the_cache() {
    if !selected() {
        return;
    }
    let project = Project::new(&ward_binary().expect("ward_binary"), Env::new()).expect("new");
    write_gate_project(&project);
    let root = project.dir().to_string_lossy().into_owned();
    let check = || project.ward(&["check", "--format", "json", "-C", &root]).expect("ward");
    let (cold, warm) = (check(), check());

    for text in ["Exception", "unexpected error", "not run"] {
        assert!(!cold.stderr.contains(text), "{text:?} in\n{}", cold.stderr);
    }
    assert_eq!(cold.status, FAILED, "{}", cold.stderr);
    for expected in RULES.iter().chain(&["ward:architecture/layers", "ward:architecture/cycles", "ward:secrets/github-pat", "Line coverage 50% is below the minimum of 90%", "Branch coverage 50% meets the minimum of 50%", "ward:build/no-dynamic-version"]) {
        assert!(cold.stdout.contains(expected), "the report lacks {expected:?}\n{}", cold.stdout);
    }
    assert!(!cold.stdout.contains(&token()), "the report holds the token");
    assert_eq!(warm.status, FAILED);
    let (warm_files, cold_files) = (file_counts(&warm.stdout), file_counts(&cold.stdout));
    assert!(warm_files.iter().all(|&(analysed, cached)| analysed == 0 && cached > 0), "the second run reads every file from the cache: {warm_files:?}");
    assert_eq!(warm_files.iter().map(|&(_, cached)| cached).sum::<u64>(), cold_files.iter().map(|&(analysed, _)| analysed).sum::<u64>());
    assert_eq!(without_file_counts(&warm.stdout), without_file_counts(&cold.stdout), "a cached run prints the same report");
}

/// The files each check analysed and read from the cache, for the checks that report them.
fn file_counts(json: &str) -> Vec<(u64, u64)> {
    let report: serde_json::Value = serde_json::from_str(json).expect("json report");
    report["checks"].as_array().into_iter().flatten().filter_map(|check| {
        let files = check.get("files")?;
        Some((files["analysed"].as_u64()?, files["fromCache"].as_u64()?))
    }).collect()
}

/// The report without run times and without the file counts and summaries, which say how much came from the cache.
fn without_file_counts(json: &str) -> serde_json::Value {
    let mut report: serde_json::Value = serde_json::from_str(&without_durations(json)).expect("json report");
    for check in report["checks"].as_array_mut().into_iter().flatten() {
        if let Some(fields) = check.as_object_mut() {
            fields.remove("files");
            fields.remove("summary");
        }
    }
    report
}

#[test]
fn the_license_gate_the_sbom_and_the_notice_run_on_the_binary() {
    if !selected() {
        return;
    }
    let project = Project::new(&ward_binary().expect("ward_binary"), Env::new()).expect("new");
    project.write("package.json", "{\"name\":\"shop\",\"version\":\"1.0.0\",\"dependencies\":{\"left-pad\":\"1.3.0\"}}").expect("write");
    project.write("package-lock.json", "{\"name\":\"shop\",\"version\":\"1.0.0\",\"lockfileVersion\":3,\"requires\":true,\"packages\":{\"\":{\"name\":\"shop\",\"version\":\"1.0.0\",\"dependencies\":{\"left-pad\":\"1.3.0\"}},\"node_modules/left-pad\":{\"version\":\"1.3.0\"}}}").expect("write");
    project.write("node_modules/left-pad/package.json", "{\"name\":\"left-pad\",\"version\":\"1.3.0\",\"license\":\"MIT\"}").expect("write");
    project.write("ward.toml", "version = 2\n\n[checks.license]\nuses = \"license\"\ndeny = [\"MIT\"]\n").expect("write");
    let root = project.dir().to_string_lossy().into_owned();

    let gate = project.ward(&["check", "--format", "json", "-C", &root]).expect("ward");
    let sbom = project.ward(&["sbom", "--directory", &root]).expect("ward");
    let notice = project.ward(&["licenses", "--directory", &root]).expect("ward");

    assert_eq!(gate.status, FAILED, "{}", gate.stderr);
    assert!(gate.stdout.contains("ward:license/denied"), "{}", gate.stdout);
    assert_eq!(sbom.status, 0, "{}", sbom.stderr);
    assert!(sbom.stdout.contains("CycloneDX") && sbom.stdout.contains("pkg:npm/left-pad@1.3.0"), "{}", sbom.stdout);
    assert_eq!(notice.status, 0, "{}", notice.stderr);
    assert!(notice.stdout.contains("left-pad") && notice.stdout.contains("MIT"), "{}", notice.stdout);
}

#[test]
fn format_check_write_and_recheck_across_every_language() {
    if !selected() {
        return;
    }
    let project = Project::new(&ward_binary().expect("ward_binary"), Env::new()).expect("new");
    for (name, text) in [
        ("src/Main.java", "class Main{int x;}\n"),
        ("app/Main.kt", "package app\n\nclass Main {\nval x:Int=1\n}\n"),
        ("web/app.ts", "const a:number=1\n"),
        ("web/app.js", "const b=2\n"),
        ("py/main.py", "def f(x):\n      return x\n"),
        ("ios/App.swift", "struct App{let x:Int}\n"),
        ("rust/main.rs", "fn main(){let a=1+2;}\n"),
        ("lib/App.cs", "class App{int x;}\n"),
    ] {
        project.write(name, text).expect("write");
    }
    let root = project.dir().to_string_lossy().into_owned();

    let check = project.ward(&["format", "-C", &root, "--check"]).expect("ward");
    assert_eq!(check.status, FAILED, "{}", check.stderr);
    assert!(check.stdout.contains("needs formatting src/Main.java"), "{}", check.stdout);
    let write = project.ward(&["format", "-C", &root]).expect("ward");
    assert_eq!(write.status, 0, "{}", write.stderr);
    assert_ne!(project.read("web/app.ts").expect("read"), "const a:number=1\n");
    let recheck = project.ward(&["format", "-C", &root, "--check"]).expect("ward");
    assert_eq!(recheck.status, 0, "{}", recheck.stderr);
    assert!(!recheck.stderr.contains("Exception"));
}

#[test]
fn api_compat_reports_a_member_removed_since_the_latest_release_tag() {
    if !selected() {
        return;
    }
    let java = Project::new(&ward_binary().expect("ward_binary"), Env::new()).expect("new");
    java.write("pom.xml", "<project><modelVersion>4.0.0</modelVersion><groupId>shop</groupId><artifactId>shop</artifactId><version>1</version></project>\n").expect("write");
    java.write("src/main/java/shop/Client.java", "package shop;\n\npublic class Client {\n  public void open() {}\n  public void close() {}\n}\n").expect("write");
    let removed = remove_since_the_tag(&java, "src/main/java/shop/Client.java", "package shop;\n\npublic class Client {\n  public void open() {}\n}\n");
    assert!(removed.contains("api-compat:member-removed") && removed.contains("shop.Client#close"), "{removed}");

    let kotlin = Project::new(&ward_binary().expect("ward_binary"), Env::new()).expect("new");
    kotlin.write("build.gradle.kts", "plugins { kotlin(\"jvm\") }\n").expect("write");
    kotlin.write("src/main/kotlin/shop/Client.kt", "package shop\n\nclass Client {\n  fun open() {}\n  fun close() {}\n}\n").expect("write");
    let removed = remove_since_the_tag(&kotlin, "src/main/kotlin/shop/Client.kt", "package shop\n\nclass Client {\n  fun open() {}\n}\n");
    assert!(removed.contains("api-compat:member-removed") && removed.contains("shop.Client#close"), "{removed}");
}

/// Commits and tags the project, commits `revised` over `path` and returns the stdout of the check.
fn remove_since_the_tag(project: &Project, path: &str, revised: &str) -> String {
    project.write("ward.toml", "version = 2\n\n[checks.api-compat]\nuses = \"api-compat\"\n").expect("write");
    let git = |args: &[&str]| {
        let config = ["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"];
        let run = project.run("git", &[config.as_slice(), args].concat()).expect("run");
        assert_eq!(run.status, 0, "git {args:?}\n{}", run.output());
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "release"]);
    git(&["tag", "v1.0.0"]);
    project.write(path, revised).expect("write");
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "remove close"]);
    let root = project.dir().to_string_lossy().into_owned();
    let run = project.ward(&["check", "--format", "json", "-C", &root]).expect("ward");
    assert!(!run.stderr.contains("Exception") && !run.stderr.contains("unexpected error"), "{}", run.stderr);
    assert_eq!(run.status, FAILED, "{}", run.stderr);
    run.stdout
}

#[test]
fn durations_are_zeroed_whatever_their_digits() {
    assert_eq!(without_durations("{\"durationMs\":1234,\"x\":1,\"durationMs\":5}"), "{\"durationMs\":0,\"x\":1,\"durationMs\":0}");
}

#[test]
fn the_fixture_the_wizard_runs_on_exists() {
    assert!(Path::new(&testdata().join("fixtures/maven-project/pom.xml")).is_file());
}
