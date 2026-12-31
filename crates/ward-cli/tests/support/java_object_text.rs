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

/// Edits that add a declaration which proves and disproves nothing.
fn unrelated_edits() -> Vec<(&'static str, Edit)> {
    let write = |name, path, text| (name, Edit::Write(path, text));
    vec![
        write("a Kotlin object in a function", "src/main/kotlin/shop/Task.kt", "package shop\n\nfun task() {\n    val r = object : Runnable {\n        override fun run() {}\n    }\n}\n"),
        write("a Kotlin import under another name", "src/main/kotlin/shop/Task.kt", "package shop\n\nimport java.util.Date as D\n\nfun task() {\n    val r = object : Runnable {\n        override fun run() {}\n    }\n}\n"),
        write("a local class in a Java method", "src/main/java/shop/Job.java", "package shop;\n\npublic class Job {\n    void run() {\n        class Step {}\n    }\n}\n"),
        write("a new word in a file that does not parse", "src/main/java/shop/Broken.java", "package shop;\n\npublic class Broken {\n    void run( {\n        another();\n"),
    ]
}

#[test]
fn an_edit_that_changes_no_proof_analyses_the_edited_file_alone() {
    let project = Project::new(&[
        ("src/main/java/shop/Web.java", WEB),
        (VISIT, PLAIN_VISIT),
        (BASE, PLAIN_BASE),
        ("src/main/kotlin/shop/Task.kt", "package shop\n\nfun task() {}\n"),
        ("src/main/java/shop/Job.java", "package shop;\n\npublic class Job {\n    void run() {}\n}\n"),
        ("src/main/java/shop/Broken.java", "package shop;\n\npublic class Broken {\n    void run( {\n"),
    ]);
    for (path, text) in &configuration("**/*", "java.log-forging") {
        project.write(path, text);
    }
    let _ = project.check();
    for (name, edit) in unrelated_edits() {
        project.apply(&edit);
        let (found, analysed) = project.check();
        assert_eq!(analysed, 1, "{name}");
        assert_eq!(found, project.cold().check().0, "{name}: warm and cold differ");
    }
}
