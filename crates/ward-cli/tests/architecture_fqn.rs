//! A class written with its fully qualified name and no import is a dependency in the architecture
//! rules of Java and Kotlin, as a class named by an import is.
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const RULES: &str = r#"version = 1

[[rule]]
name = "domain-is-pure"
select = { directories = ["domain"] }
must-not-depend-on = { external = ["org.springframework"] }
because = "the domain knows no framework"

[[rule]]
name = "exact-class"
select = { directories = ["wild"] }
must-not-depend-on = { external = ["org.springframework.deep.Exact"] }
because = "one class is forbidden"

[[rule]]
name = "closed-package"
select = { directories = ["closed"] }
may-only-depend-on = { directories = ["closed"] }
because = "closed stays closed"
"#;

struct Project(PathBuf);

impl Project {
    fn new() -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-architecture-fqn-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&root);
        let project = Project(root);
        project.write("ward.toml", "version = 2\n[checks.ward]\nuses = \"ward\"\n");
        project.write("ward-architecture.toml", RULES);
        project
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, text).expect("write");
    }

    fn report(&self) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_ward")).args(["check", "--gate", "ward", "--max-findings", "0", "-C"]).arg(&self.0).env("WARD_NO_UPDATE_CHECK", "1").output().expect("ward runs");
        format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const JAVA_BODY: &str = "package app.domain;\n\npublic class Shapes {\n  private org.springframework.field.F f;\n  void take(org.springframework.param.P p) {}\n  org.springframework.ret.R give() { return null; }\n  Object make() { return new org.springframework.created.N(); }\n  Object cast(Object o) { return (org.springframework.cast.C) o; }\n  boolean test(Object o) { return o instanceof org.springframework.test.T; }\n  @org.springframework.ann.A void annotated() {}\n  void call() { org.springframework.stat.S.go(); }\n}\n";

const KOTLIN_BODY: &str = "package app.domain\n\nclass KShapes {\n  val f: org.springframework.kfield.F? = null\n  fun take(p: org.springframework.kparam.P) {}\n  fun give(): org.springframework.kret.R? = null\n  fun make(): Any = org.springframework.kcreated.N()\n  fun cast(o: Any) = o as org.springframework.kcast.C\n  fun test(o: Any) = o is org.springframework.ktest.T\n  @org.springframework.kann.A fun annotated() {}\n  fun call() { org.springframework.kstat.S.go() }\n}\n";

#[test]
fn every_qualified_use_without_an_import_is_an_external_dependency() {
    let project = Project::new();
    project.write("src/main/java/app/domain/Shapes.java", JAVA_BODY);
    project.write("src/main/kotlin/app/domain/KShapes.kt", KOTLIN_BODY);
    let report = project.report();
    for package in ["field", "param", "ret", "created", "cast", "test", "ann", "stat", "kfield", "kparam", "kret", "kcreated", "kcast", "ktest", "kann", "kstat"] {
        let name = format!("must not depend on org.springframework.{package}.");
        assert!(report.contains(&name), "{name} missing from {report}");
    }
}

#[test]
fn a_simple_name_under_a_wildcard_import_is_a_dependency_on_the_class_it_resolves_to() {
    let project = Project::new();
    project.write("src/main/java/app/wild/J.java", "package app.wild;\n\nimport org.springframework.deep.*;\n\npublic class J { Exact e; Other o; }\n");
    project.write("src/main/kotlin/app/wild/K.kt", "package app.wild\n\nimport org.springframework.deep.*\n\nclass K(val e: Exact, val o: Other)\n");
    let report = project.report();
    assert!(report.contains("src/main/java/app/wild/J.java") && report.contains("src/main/kotlin/app/wild/K.kt"), "{report}");
    assert_eq!(report.matches("must not depend on org.springframework.deep.Exact").count(), 2, "{report}");
    assert!(!report.contains("deep.Other"), "{report}");
}

#[test]
fn a_local_name_or_a_project_class_like_a_package_prefix_is_no_dependency() {
    let project = Project::new();
    project.write("src/main/java/app/domain/Local.java", "package app.domain;\n\npublic class Local {\n  int m(String org) { return org.springframework.length(); }\n}\n");
    project.write("src/main/java/app/domain/org.java", "package app.domain;\n\npublic class org { public static int[] springframework; }\n");
    project.write("src/main/java/app/domain/Uses.java", "package app.domain;\n\npublic class Uses { int n() { return org.springframework.length; } }\n");
    project.write("src/main/kotlin/app/domain/KLocal.kt", "package app.domain\n\nfun m(org: String) = org.springframework.length\n\nclass KUses { fun n() = org.springframework.size }\n");
    project.write("src/main/kotlin/app/domain/org.kt", "package app.domain\n\nobject org { val springframework = listOf(1) }\n");
    let report = project.report();
    assert!(!report.contains("must not depend on org.springframework"), "{report}");
}

#[test]
fn a_qualified_project_class_without_an_import_breaks_may_only_depend_on() {
    let project = Project::new();
    project.write("src/main/java/app/infrastructure/Db.java", "package app.infrastructure;\n\npublic class Db {}\n");
    project.write("src/main/java/app/closed/J.java", "package app.closed;\n\npublic class J { app.infrastructure.Db db; }\n");
    project.write("src/main/kotlin/app/closed/K.kt", "package app.closed\n\nclass K(val db: app.infrastructure.Db)\n");
    let report = project.report();
    assert!(report.contains("src/main/java/app/closed/J.java may not depend on src/main/java/app/infrastructure/Db.java"), "{report}");
    assert!(report.contains("src/main/kotlin/app/closed/K.kt may not depend on src/main/java/app/infrastructure/Db.java"), "{report}");
}

#[test]
fn the_example_of_the_issue_is_reported() {
    let project = Project::new();
    project.write("src/main/java/app/domain/Order.java", "package app.domain;\n\npublic final class Order {\n  private org.springframework.http.HttpMethod method;\n}\n");
    let report = project.report();
    assert!(report.contains("src/main/java/app/domain/Order.java must not depend on org.springframework.http.HttpMethod"), "{report}");
}
