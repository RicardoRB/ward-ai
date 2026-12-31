//! Warm and cold runs after edits of a file that holds only functions that another Kotlin file
//! calls.
use crate::configuration;
use crate::edited_project::Project;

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
