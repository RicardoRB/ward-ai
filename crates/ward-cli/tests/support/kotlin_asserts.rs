//! Warm and cold runs after edits of a file that declares a `check` of its own for a Kotlin guard of
//! another file.
use crate::configuration;
use crate::edited_project::Project;

/// #1415: a `check` of the package, declared in another file, need not throw, so it asserts nothing.
#[test]
fn kotlin_check_declared_in_another_file_is_part_of_the_cache_key() {
    let (web, own) = ("src/main/kotlin/shop/Web.kt", "src/main/kotlin/shop/Checks.kt");
    let guarded = "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nclass Web {\n    fun handle(request: HttpServletRequest) {\n        val name = request.getParameter(\"cmd\")\n        check(name == \"ls\")\n        Runtime.getRuntime().exec(name)\n    }\n\n    fun within(request: HttpServletRequest, validator: shop.util.Validator) {\n        validator.apply {\n            val name = request.getParameter(\"cmd\")\n            check(name == \"ls\")\n            Runtime.getRuntime().exec(name)\n        }\n    }\n}\n";
    let other = "package shop\n\nfun size() = 1\n";
    let warm = Project::new(&[(web, guarded), (own, other)]);
    for (path, text) in &configuration("**/*.kt", "kotlin.command-injection") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(base.is_empty(), "the standard check throws unless the value is the literal: {base:?}");
    let silent = "package shop\n\nfun check(value: Boolean) {}\n";
    let member = "package shop.util\n\nclass Validator {\n    fun check(value: Boolean) {}\n}\n";
    // A member can only stand in front of the standard function inside the lambda of a receiver.
    for (name, text, expected) in [("own check", silent, 2), ("removed", other, 0), ("member of another package", member, 1), ("removed again", other, 0)] {
        warm.write(own, text);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
        assert_eq!(found.len(), expected, "{name}: {found:?}");
    }
}
