//! Warm and cold runs after edits of a file that holds only a parent of the receiver of a Kotlin
//! extension.
use crate::configuration;
use crate::edited_project::Project;

/// `println` in an extension is the standard one only while the receiver, and all its parents,
/// are read and hold no `println`: an edit of the parent's file alone must reach the warm run.
#[test]
fn kotlin_warm_and_cold_runs_agree_on_what_a_parent_in_another_file_lacks() {
    let dir = "src/main/kotlin/shop";
    let parent = "src/main/kotlin/shop/Parent.kt";
    let base = "package shop\n\ninterface Parent\n";
    let warm = Project::new(&[
        (&format!("{dir}/Extension.kt"), "package shop\n\nfun Format.log() {\n    println(\"x\")\n}\n"),
        (&format!("{dir}/Format.kt"), "package shop\n\ninterface Format : Parent\n"),
        (parent, base),
    ]);
    for (path, text) in &configuration("**/*.kt", "kotlin.forbidden-method-call") {
        warm.write(path, text);
    }
    let (first, _) = warm.check();
    assert_eq!(first.len(), 1, "the parent holds no println: {first:?}");
    let steps = [
        ("parent of the parent is missing", "package shop\n\ninterface Parent : Missing\n", 0),
        ("parent of the parent resolves", base, 1),
        ("parent is missing", "package shop\n\ninterface Renamed\n", 0),
        ("parent resolves", base, 1),
        ("println added", "package shop\n\ninterface Parent {\n    fun println(text: String) {}\n}\n", 0),
        ("println removed", base, 1),
    ];
    for (name, text, findings) in steps {
        warm.write(parent, text);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
        assert_eq!(found.len(), findings, "{name}: {found:?}");
    }
}
