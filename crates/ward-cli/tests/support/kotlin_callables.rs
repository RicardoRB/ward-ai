//! Warm and cold runs after edits of a file that holds only functions that another Kotlin file
//! calls.
use crate::configuration;
use crate::edited_project::{Edit, Project};

/// Whether an argument can be named depends on the function that another file declares: it is
/// added, renamed and given a `vararg`, and the warm run must follow each.
#[test]
fn kotlin_warm_and_cold_runs_agree_on_the_parameters_of_a_function_of_another_file() {
    let callee = "src/main/kotlin/shop/Lib.kt";
    let plain = "package shop\n\nfun pour(a: Any, b: Any, c: Any, d: Any) {}\n";
    let warm = Project::new(&[
        ("src/main/kotlin/shop/Use.kt", "package shop\n\nfun use(v: Any) {\n    pour(v, v, v, v)\n}\n"),
        (callee, "package shop\n"),
    ]);
    for (path, text) in &configuration("**/*.kt", "kotlin.named-arguments") {
        warm.write(path, text);
    }
    let (first, _) = warm.check();
    assert_eq!(first.len(), 0, "no function is declared: {first:?}");
    let steps = [
        ("function added", plain.to_owned(), 1),
        ("function renamed", plain.replace("pour", "drain"), 0),
        ("function renamed back", plain.to_owned(), 1),
        ("vararg added", plain.replace("a: Any, b: Any", "a: Any, vararg b: Any"), 0),
        ("vararg removed", plain.to_owned(), 1),
    ];
    for (name, text, findings) in steps {
        warm.write(callee, &text);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
        assert_eq!(found.len(), findings, "{name}: {found:?}");
    }
}

const LIB: &str = "src/main/kotlin/shop/Lib.kt";
const USE: &str = "src/main/kotlin/shop/Use.kt";

/// A project whose `Use.kt` is `caller`, beside `Lib.kt` and two files that call neither.
fn called(caller: &str, lib: &str) -> Project {
    let warm = Project::new(&[
        (USE, caller),
        (LIB, lib),
        ("src/main/kotlin/shop/Other.kt", "package shop\n\nfun other(v: Any): Any = v\n"),
        ("src/main/kotlin/shop/Last.kt", "package shop\n\nclass Pan {\n    fun shake(v: Any): Any = v\n}\n"),
    ]);
    for (path, text) in &configuration("**/*.kt", "kotlin.named-arguments") {
        warm.write(path, text);
    }
    warm
}

/// Runs warm after `edit`, checks that a cold run finds the same, and that the warm one analysed
/// `analysed` files.
fn follows(warm: &Project, edit: &Edit, name: &str, analysed: usize, findings: usize) {
    warm.apply(edit);
    let (found, files) = warm.check();
    assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
    assert_eq!(found.len(), findings, "{name}: {found:?}");
    assert_eq!(files, analysed, "{name}: files analysed");
}

/// What the files declare is in the key of the files that write the name, not of every file: only
/// the edited file is analysed again for a declaration that no other file names.
#[test]
fn a_declaration_is_read_again_only_by_the_files_that_write_its_name() {
    let caller = "package shop\n\nfun use(v: Any) {\n    pour(v, v, v, v)\n}\n\nclass Tin {\n    private fun seal(top: Any) {}\n    fun close(v: Any) = seal(v)\n}\n";
    let base = "package shop\n\nfun pour(a: Any, b: Any, c: Any, d: Any) {}\n\nclass Jar {\n    private fun seal(lid: Any) {}\n}\n";
    // The caller declares a private function of the same name, which no other file can ask for.
    let warm = called(caller, base);
    assert_eq!(warm.check().0.len(), 1);
    let added = format!("{base}\nfun stir(spoon: Any) {{}}\n");
    let steps = [
        ("a public function added", added.clone(), 1, 1),
        ("a function added that another file only declares a member of", format!("{added}\nfun shake(a: Any) {{}}\n"), 1, 1),
        ("an extension added under a called name", format!("{added}\nfun Any.pour(a: Any) {{}}\n"), 1, 1),
        ("its parameter renamed", added.replace("spoon: Any", "ladle: Any"), 1, 1),
        ("a parameter of a private method renamed", added.replace("lid: Any", "cap: Any"), 1, 1),
        ("a parameter of the called function renamed", base.replace("d: Any", "e: Any"), 2, 1),
        ("the called function takes a vararg", base.replace("a: Any, b: Any", "a: Any, vararg b: Any"), 2, 0),
    ];
    for (name, text, analysed, findings) in steps {
        follows(&warm, &Edit::Write(LIB, Box::leak(text.into_boxed_str())), name, analysed, findings);
    }
}

/// A call reaches a declaration through an alias, a wildcard import or a type alias, and the
/// declaration can leave its package or the project.
#[test]
fn kotlin_warm_and_cold_runs_agree_on_declarations_reached_through_imports() {
    let lib = "package store\n\nfun pour(a: Any, b: Any, c: Any, d: Any) {}\n\nclass Jar(a: Any, b: Any, c: Any, d: Any)\n\ntypealias Pot = Jar\n";
    let named = lib.replace("a: Any, b: Any", "a: Any, vararg b: Any");
    let callers = [
        ("an import alias", "package shop\n\nimport store.pour as tip\n\nfun use(v: Any) {\n    tip(v, v, v, v)\n}\n"),
        ("a wildcard import", "package shop\n\nimport store.*\n\nfun use(v: Any) {\n    pour(v, v, v, v)\n}\n"),
        ("a constructor", "package shop\n\nimport store.Jar\n\nfun use(v: Any) {\n    Jar(v, v, v, v)\n}\n"),
        ("a type alias", "package shop\n\nimport store.Pot\n\nfun use(v: Any) {\n    Pot(v, v, v, v)\n}\n"),
    ];
    for (form, caller) in callers {
        let warm = called(caller, lib);
        let (first, _) = warm.check();
        assert_eq!(first, warm.cold().check().0, "{form}");
        let edits = [
            ("vararg added", Edit::Write(LIB, Box::leak(named.clone().into_boxed_str()))),
            ("vararg removed", Edit::Write(LIB, Box::leak(lib.to_owned().into_boxed_str()))),
            ("moved to another package", Edit::Write(LIB, Box::leak(lib.replace("package store", "package depot").into_boxed_str()))),
            ("moved back", Edit::Write(LIB, Box::leak(lib.to_owned().into_boxed_str()))),
            ("file removed", Edit::Remove(LIB)),
        ];
        for (name, edit) in &edits {
            warm.apply(edit);
            assert_eq!(warm.check().0, warm.cold().check().0, "{form}, {name}: warm and cold differ");
        }
    }
}

/// The line and the certainty of each finding of a report's `findings`, by line.
fn places(findings: &[serde_json::Value]) -> Vec<(u64, String)> {
    let mut places: Vec<(u64, String)> = findings
        .iter()
        .map(|finding| (finding["line"].as_u64().expect("a line"), finding["certainty"].as_str().unwrap_or("high").to_owned()))
        .collect();
    places.sort();
    places
}

/// The findings of a check of `project` that finds no JDK: no `JAVA_HOME` and no `java` on the
/// `PATH`. On macOS Ward also asks `/usr/libexec/java_home`, which a test cannot hide.
#[cfg(not(target_os = "macos"))]
fn without_a_jdk(project: &Project) -> Vec<serde_json::Value> {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ward"))
        .args(["check", "--format", "json"])
        .current_dir(&project.0)
        .env_remove("WARD_JOBS")
        .env_remove("JAVA_HOME")
        .env("PATH", project.0.join("no-programs"))
        .output()
        .expect("run ward");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("report: {output:?}"));
    report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}")).clone()
}

/// A project whose extensions print: on types of another file, of the JDK and of nobody.
fn printing_extensions() -> Project {
    let lib = "package shop\n\nopen class Printer {\n    fun println(x: String) {}\n}\n\nclass Journal : Printer()\n\nclass Plain\n";
    let caller = "package shop\n\nimport java.io.PrintWriter\n\nfun Printer.a() {\n    println(\"x\")\n}\nfun Journal?.b() {\n    println(\"x\")\n}\nfun PrintWriter.c() {\n    println(\"x\")\n}\nfun Sheet.d() {\n    println(\"x\")\n}\nfun Plain.e() {\n    println(\"x\")\n}\nfun free() = println(\"x\")\n";
    let project = Project::new(&[(USE, caller), (LIB, lib)]);
    for (path, text) in &configuration("**/*.kt", "kotlin.forbidden-method-call") {
        project.write(path, text);
    }
    project
}

/// End to end: an extension on a type that the project declares in another file, or on a JDK type,
/// is silent when that type has a `println`; only the types nothing describes leave the call to
/// the standard output in doubt.
#[test]
fn a_kotlin_println_in_an_extension_reads_the_receiver_of_another_file() {
    let (found, _) = printing_extensions().check();
    let found: Vec<serde_json::Value> = found.iter().map(|finding| serde_json::from_str(finding).expect("a finding")).collect();
    let high = |line| (line, "high".to_owned());
    assert_eq!(places(&found), [(15, "low".to_owned()), high(18), high(20)], "{found:?}");
}

/// Without a JDK the run has no facts, so only the call that needs none is reported.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_kotlin_println_in_an_extension_is_silent_without_a_jdk() {
    let found = without_a_jdk(&printing_extensions());
    assert_eq!(places(&found), [(20, "high".to_owned())], "{found:?}");
}
