//! #1406: after an edit, the preparation that reads other files takes a stored entry of each
//! unchanged file and parses only the edited one.
use crate::configuration;
use crate::edited_project::{Edit, Project};

/// The files a comment in `edited` leaves the preparation to parse: the run after it parses one of
/// `files` files and reports what a cold run reports.
fn parses_only_the_edited_file(glob: &str, rule: &str, files: &[(&str, &str)], edited: &'static str, comment: &'static str) {
    let project = Project::new(files);
    for (path, text) in &configuration(glob, rule) {
        project.write(path, text);
    }
    let (_, _, cold_log) = project.run();
    let count = files.len();
    assert!(cold_log.contains(&format!("event=flow-entries files={count} parsed={count} stored={count}")), "{rule}: {cold_log}");
    project.apply(&Edit::Prepend(edited, comment));
    let (found, _, log) = project.run();
    assert!(log.contains(&format!("event=flow-entries files={count} parsed=1 stored=1")), "{rule}: {log}");
    assert_eq!(found, project.cold().check().0, "{rule}: warm and cold differ");
}

#[test]
fn a_python_edit_parses_one_file_for_the_entries() {
    let files = [("web.py", "from files import read\n\n\ndef page(name):\n    return read(name)\n"), ("files.py", "def read(path):\n    return open(path).read()\n")];
    parses_only_the_edited_file("**/*.py", "python.path-injection", &files, "files.py", "# a note\n");
}

#[test]
fn a_java_edit_parses_one_file_for_the_entries() {
    let files = [("A.java", "public class A {\n    void run() {\n        B.go();\n    }\n}\n"), ("B.java", "public class B {\n    static void go() {\n    }\n}\n")];
    parses_only_the_edited_file("**/*.java", "java.command-injection", &files, "B.java", "// a note\n");
}

#[test]
fn a_kotlin_edit_parses_one_file_for_the_entries() {
    let files = [("A.kt", "class A {\n    fun run() = B.go()\n}\n"), ("B.kt", "object B {\n    fun go() = 1\n}\n")];
    parses_only_the_edited_file("**/*.kt", "kotlin.command-injection", &files, "B.kt", "// a note\n");
}

#[test]
fn a_csharp_edit_parses_one_file_for_the_entries() {
    let files = [("A.cs", "public class A\n{\n    public void Run() => B.Go();\n}\n"), ("B.cs", "public static class B\n{\n    public static void Go() { }\n}\n")];
    parses_only_the_edited_file("**/*.cs", "csharp.command-injection", &files, "B.cs", "// a note\n");
}

#[test]
fn a_typescript_edit_parses_one_file_for_the_entries() {
    let files = [("a.ts", "import { go } from './b';\n\nexport function run() {\n  return go();\n}\n"), ("b.ts", "export function go() {\n  return 1;\n}\n")];
    parses_only_the_edited_file("**/*.ts", "typescript.command-injection", &files, "b.ts", "// a note\n");
}
