//! #1414: `java.log-forging` is silent for an object whose class writes only its identity, which the
//! declarations of other files decide: each way they can come to write its content changes the
//! findings of the unedited file that logs it, in a warm run as in a cold one.
use crate::configuration;
use crate::edited_project::{Edit, Project};

const WEB: &str = "package shop;\n\nimport org.slf4j.Logger;\nimport org.springframework.web.bind.annotation.RequestBody;\n\npublic class Web {\n    void add(@RequestBody Visit visit, Logger log) {\n        log.info(\"saving {}\", visit);\n    }\n}\n";
const VISIT: &str = "src/main/java/shop/Visit.java";
const PLAIN_VISIT: &str = "package shop;\n\npublic class Visit extends Record0 {\n    String note;\n}\n";
const BASE: &str = "src/main/java/shop/Record0.java";
const PLAIN_BASE: &str = "package shop;\n\npublic class Record0 {\n    String id;\n}\n";
const OTHER: &str = "src/main/java/shop/Other.java";

/// Each step writes one file and tells how many findings the run then reports.
fn steps() -> Vec<(&'static str, Edit, usize)> {
    let write = |name, path, text, findings| (name, Edit::Write(path, text), findings);
    vec![
        write("toString in the class", VISIT, "package shop;\n\npublic class Visit extends Record0 {\n    String note;\n\n    public String toString() {\n        return note;\n    }\n}\n", 1),
        write("class plain again", VISIT, PLAIN_VISIT, 0),
        write("toString in the superclass", BASE, "package shop;\n\npublic class Record0 {\n    String id;\n\n    public String toString() {\n        return id;\n    }\n}\n", 1),
        write("superclass plain again", BASE, PLAIN_BASE, 0),
        write("toString in a new subclass", OTHER, "package shop;\n\npublic class Other extends Visit {\n    public String toString() {\n        return note;\n    }\n}\n", 1),
        ("subclass removed", Edit::Remove(OTHER), 0),
        write("toString in an anonymous subclass", OTHER, "package shop;\n\npublic class Other {\n    Object make() {\n        return new Visit() {\n            public String toString() {\n                return note;\n            }\n        };\n    }\n}\n", 1),
        ("anonymous subclass removed", Edit::Remove(OTHER), 0),
        write("a subclass in Kotlin", "src/main/kotlin/shop/Sub.kt", "package shop\n\nclass Sub : Visit()\n", 1),
        ("Kotlin subclass removed", Edit::Remove("src/main/kotlin/shop/Sub.kt"), 0),
        write("@Data on a nested subclass", OTHER, "package shop;\n\npublic class Other {\n    @lombok.Data\n    public static class Sub extends Visit {}\n}\n", 1),
        ("nested subclass removed", Edit::Remove(OTHER), 0),
        // The syntax error is a finding too.
        write("a subclass in a file that does not parse", OTHER, "package shop;\n\npublic class Other extends Visit {\n    public String toString( {\n        return note;\n", 2),
        ("broken file removed", Edit::Remove(OTHER), 0),
        write("@Data on the class", VISIT, "package shop;\n\nimport lombok.Data;\n\n@Data\npublic class Visit extends Record0 {\n    String note;\n}\n", 1),
        write("@Data removed", VISIT, PLAIN_VISIT, 0),
        write("an annotation of the project takes the name of a listed one", VISIT, "package shop;\n\nimport javax.persistence.*;\n\n@Entity\npublic class Visit extends Record0 {\n    String note;\n}\n", 0),
        write("the listed name is declared", OTHER, "package shop;\n\npublic @interface Entity {}\n", 1),
    ]
}

#[test]
fn what_other_files_say_of_the_text_of_a_logged_object_is_part_of_the_cache_key() {
    let warm = Project::new(&[("src/main/java/shop/Web.java", WEB), (VISIT, PLAIN_VISIT), (BASE, PLAIN_BASE)]);
    for (path, text) in &configuration("**/*", "java.log-forging") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(base.is_empty(), "the object is written as its identity: {base:?}");
    for (name, edit, expected) in steps() {
        warm.apply(&edit);
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), expected, "{name}: {found:?}");
    }
}
