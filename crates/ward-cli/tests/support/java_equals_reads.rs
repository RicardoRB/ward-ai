//! The types an `equals` of another file accepts depend on which classes exist.
use super::configuration;
use super::edited_project::{Edit, Project};

#[test]
fn java_type_that_an_equals_accepts_is_part_of_the_cache_key() {
    let key = "src/main/java/app/Key.java";
    let other = "src/main/java/lib/Other.java";
    let own = "src/main/java/app/Other.java";
    let warm = Project::new(&[
        (key, "package app;\n\nimport lib.*;\n\npublic final class Key {\n    @Override\n    public boolean equals(Object o) {\n        return o instanceof Other;\n    }\n}\n"),
        (other, "package lib;\n\npublic final class Other {\n}\n"),
        ("src/main/java/app/Use.java", "package app;\n\npublic class Use {\n    public boolean same(Key key, lib.Other other) {\n        return key.equals(other);\n    }\n}\n"),
    ]);
    for (path, text) in &configuration("**/*.java", "java.equals-on-unrelated-types") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(base.is_empty(), "the equals accepts lib.Other: {base:?}");
    let edits = [("a class of the package", Edit::Write(own, "package app;\n\npublic final class Other {\n}\n"), 1), ("removed", Edit::Remove(own), 0)];
    for (name, edit, expected) in edits {
        warm.apply(&edit);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
        assert_eq!(found.len(), expected, "{name}: {found:?}");
    }
}
