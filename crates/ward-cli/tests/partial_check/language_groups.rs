//! #1406: a check after an edit reads only the files of the languages that are read together with
//! those of the edited files, and reports what a full check reports for them.

use crate::edited_project::{Edit, Project};
use crate::flows::{FLOWS, Flow};
use crate::project::{check, check_of, project, step};

/// The languages that the mixed project has a flow of, each with the languages read with it. The
/// directory of the Kotlin flow is a package of its own, apart from the Java one.
const LANGUAGES: [(&str, &[&str]); 8] = [
    ("python", &["Python"]),
    ("java", &["Java", "Kotlin"]),
    ("kotlin", &["Java", "Kotlin"]),
    ("csharp", &["CSharp"]),
    ("typescript", &["TypeScript", "JavaScript"]),
    ("javascript", &["TypeScript", "JavaScript"]),
    ("rust", &["Rust"]),
    ("swift", &["Swift"]),
];
const ALL: [&str; 8] = ["Java", "Kotlin", "Python", "TypeScript", "JavaScript", "Swift", "CSharp", "Rust"];

/// A Kotlin file that follows data into a Java one.
const BRIDGE: [(&str, &str); 2] = [
    ("src/main/java/bridge/Source.java", "package bridge;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Source {\n    public static String wanted(HttpServletRequest request) {\n        return request.getParameter(\"cmd\");\n    }\n}\n"),
    ("src/main/kotlin/bridge/Bridge.kt", "package bridge\n\nimport javax.servlet.http.HttpServletRequest\n\nclass Bridge {\n    fun run(request: HttpServletRequest) {\n        Runtime.getRuntime().exec(Source.wanted(request))\n    }\n}\n"),
];

fn flow(name: &str) -> &'static Flow {
    FLOWS.iter().find(|flow| flow.name == name).expect("a flow of the language")
}

/// The path of a flow's file in the mixed project: the Kotlin files are apart from the Java ones,
/// and the TypeScript files from the JavaScript ones.
fn placed(name: &str, path: &str) -> String {
    match name {
        "kotlin" => path.replace("/shop/", "/shopk/"),
        "typescript" | "javascript" => path.replace("src/", &format!("{name}/")),
        _ => path.to_owned(),
    }
}

fn mixed() -> Project {
    let mut files: Vec<(String, String)> = Vec::new();
    for (name, _) in LANGUAGES {
        let flow = flow(name);
        for (path, text) in flow.fixed.iter().chain([&flow.source, &flow.sink]) {
            let text = if name == "kotlin" { text.replace("package shop", "package shopk") } else { (*text).to_owned() };
            files.push((placed(name, path), text));
        }
    }
    files.extend(BRIDGE.map(|(path, text)| (path.to_owned(), text.to_owned())));
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    let rules: Vec<String> = LANGUAGES.iter().map(|(name, _)| format!("\"{name}.{}\"", flow(name).injection)).collect();
    project("**/*", &format!("preset = \"none\"\ninclude = [{}]", rules.join(", ")), "", &files)
}

/// The languages that the log of a run says the preparation read.
fn read(log: &str) -> Vec<&str> {
    let line = log.lines().find_map(|line| line.split("event=related-languages read={").nth(1)).unwrap_or_else(|| panic!("no languages: {log}"));
    line.split('}').next().unwrap_or_default().split(", ").collect()
}

fn edited(project: &Project, path: &'static str, languages: &[&str]) {
    let comment = if path.ends_with(".py") { "# a note\n" } else { "// a note\n" };
    let (partial, full) = step(project, &[Edit::Prepend(path, comment)], &[path], path);
    assert!(partial.findings.iter().any(|finding| finding["file"].as_str().is_some_and(|file| file.replace('\\', "/") == path)), "{path}: the flow is found: {:?}", partial.findings);
    let read = read(&partial.log);
    for language in ALL {
        assert_eq!(read.contains(&language), languages.contains(&language), "{path}: {language} in {read:?}");
    }
    assert_eq!(full.analysed, 0, "{path}: the check after the edit stored the file under the key of a full check");
}

#[test]
fn an_edit_in_each_language_of_a_mixed_project_reads_its_languages_and_reports_what_a_full_check_reports() {
    let project = mixed();
    check(&project, &[]);
    edited(&project, "files.py", &["Python"]);
    edited(&project, "src/main/java/shop/Shell.java", &["Java", "Kotlin"]);
    edited(&project, "src/main/kotlin/shopk/Shell.kt", &["Java", "Kotlin"]);
    edited(&project, "src/main/kotlin/bridge/Bridge.kt", &["Java", "Kotlin"]);
    edited(&project, "Shell.cs", &["CSharp"]);
    edited(&project, "typescript/shell.ts", &["TypeScript", "JavaScript"]);
    edited(&project, "javascript/shell.js", &["TypeScript", "JavaScript"]);
    edited(&project, "src/shell.rs", &["Rust"]);
    edited(&project, "Sources/Core/Shell.swift", &["Swift"]);
}

/// A Java class whose supertype has the name of a type that a Python file declares, and a Rust
/// method that only a Python file calls by name.
const NAMESAKES: [(&str, &str); 6] = [
    ("src/main/java/shop/Report.java", "package shop;\n\npublic class Report extends Base {\n    public void run(javax.servlet.http.HttpServletRequest request) throws Exception {\n        Runtime.getRuntime().exec(request.getParameter(\"cmd\"));\n    }\n}\n"),
    ("models.py", "class Base:\n    def load(self, value):\n        return value\n"),
    ("caller.py", "from models import Base\n\n\ndef run(thing):\n    return thing.parse(1)\n"),
    ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
    ("src/main.rs", "mod read;\n\nfn main() {\n    let _ = crate::read::Base;\n}\n"),
    ("src/read.rs", "pub struct Base;\n\nimpl Base {\n    pub fn parse(&self, value: u8) {\n        std::process::Command::new(value.to_string()).status().unwrap();\n    }\n}\n"),
];

#[test]
fn a_name_that_two_unrelated_languages_share_leaves_the_keys_of_both_as_they_are() {
    let rules = "preset = \"none\"\ninclude = [\"java.command-injection\", \"python.command-injection\", \"rust.command-injection\"]";
    let project = project("**/*", rules, "", &NAMESAKES);
    check(&project, &[]);
    for (path, comment) in [("src/main/java/shop/Report.java", "// a note\n"), ("models.py", "# a note\n"), ("src/read.rs", "// a note\n"), ("src/main.rs", "// a note\n"), ("caller.py", "# a note\n")] {
        let (_, full) = step(&project, &[Edit::Prepend(path, comment)], &[path], path);
        assert_eq!(full.analysed, 0, "{path}: the check after the edit stored the file under the key of a full check");
    }
}

/// Files of one language of a group, which has a second one that the project has no file of.
const LONE: [(&str, &str, &str, &str); 2] = [
    ("typescript", "typescript/shell.ts", "TypeScript", "JavaScript"),
    ("kotlin", "src/main/kotlin/shopk/Shell.kt", "Kotlin", "Java"),
];

#[test]
fn a_language_of_a_group_that_the_project_has_no_file_of_is_not_read() {
    for (name, path, read_one, absent) in LONE {
        let flow = flow(name);
        let files: Vec<(String, &str)> = flow.fixed.iter().chain([&flow.source, &flow.sink]).map(|(file, text)| (placed(name, file), *text)).collect();
        let files: Vec<(&str, &str)> = files.iter().map(|(file, text)| (file.as_str(), *text)).collect();
        let project = project("**/*", &format!("preset = \"none\"\ninclude = [\"{name}.{}\"]", flow.injection), "", &files);
        check(&project, &[]);
        let log = check_of(&project, Some("edit"), &[path], &["--timings"]).log;
        assert_eq!(read(&log), [read_one], "{path}");
        assert!(log.contains(&format!("project index: {read_one}")), "{path}: {log}");
        assert!(!log.contains(&format!("project index: {absent}")), "{path}: {log}");
    }
}
