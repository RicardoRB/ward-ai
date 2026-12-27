//! #1406: the two languages of a pair read each other's declarations (Java and Kotlin, TypeScript
//! and JavaScript), and a language a unit cannot read is no part of its key.

use super::{Project, configuration};

const RULES: &str = "java.close-resource\", \"kotlin.ignored-return-value";
const LENT: &str = "package shop\n\nclass Res : java.io.Closeable {\n    override fun close() {}\n}\n";
const PLAIN: &str = "package shop\n\nclass Res {\n    fun close() {}\n}\n";
const CHECKED: &str = "package shop;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save(String x) {\n        return 1;\n    }\n}\n";
const UNCHECKED: &str = "package shop;\n\npublic class Repo {\n    public int save(String x) {\n        return 1;\n    }\n}\n";
const JVM: [(&str, &str); 5] = [
    ("src/main/kotlin/shop/Res.kt", LENT),
    ("src/main/java/shop/Repo.java", CHECKED),
    ("src/main/java/shop/CheckReturnValue.java", "package shop;\n\npublic @interface CheckReturnValue {}\n"),
    ("src/main/java/shop/Use.java", "package shop;\n\npublic class Use {\n    void run() {\n        Res res = new Res();\n    }\n}\n"),
    ("src/main/kotlin/shop/Run.kt", "package shop\n\nclass Run {\n    fun run(repo: Repo) {\n        repo.save(\"x\")\n    }\n}\n"),
];

fn project(files: &[(&str, &str)], rules: &str) -> Project {
    let project = Project::new(files);
    for (path, text) in &configuration("**/*", rules) {
        project.write(path, text);
    }
    project
}

/// The files with a finding, in the order of the report, after checking that a cold run agrees;
/// and how many files the warm run analysed.
fn found_in(warm: &Project, name: &str) -> (Vec<String>, usize) {
    let (found, analysed) = warm.check();
    assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
    let files = found.iter().map(|finding| {
        let parsed: serde_json::Value = serde_json::from_str(finding).expect("finding");
        parsed["file"].as_str().expect("file").rsplit('/').next().expect("name").to_owned()
    });
    let mut files: Vec<String> = files.collect();
    files.sort();
    (files, analysed)
}

#[test]
fn java_and_kotlin_read_the_declarations_of_each_other_warm_and_cold() {
    let warm = project(&JVM, RULES);
    let both = ["Run.kt", "Use.java"];
    assert_eq!(found_in(&warm, "base").0, both);
    for (name, path, text, expected) in [
        ("the Kotlin class stops being a resource", "src/main/kotlin/shop/Res.kt", PLAIN, ["Run.kt"].as_slice()),
        ("it is one again", "src/main/kotlin/shop/Res.kt", LENT, both.as_slice()),
        ("the Java method no longer asks for its result", "src/main/java/shop/Repo.java", UNCHECKED, ["Use.java"].as_slice()),
        ("it asks again", "src/main/java/shop/Repo.java", CHECKED, both.as_slice()),
    ] {
        warm.write(path, text);
        assert_eq!(found_in(&warm, name).0, expected, "{name}");
    }
}

#[test]
fn typescript_and_javascript_read_the_declarations_of_each_other_warm_and_cold() {
    let library = "interface Uint8Array { sort(): this }\ninterface Array<T> { sort(): this; length: number; [n: number]: T }\n";
    let (bytes_export, list_export) = ("export { bytes as load } from './typed';\n", "export { list as load } from './typed';\n");
    let typed = "export function bytes(): Uint8Array { return new Uint8Array(1); }\nexport function list(): number[] { return []; }\nexport function other(): Uint8Array { return new Uint8Array(1); }\n";
    let changed = typed.replace("other(): Uint8Array { return new Uint8Array(1); }", "other(): number[] { return []; }");
    let files = [
        ("package.json", "{\n  \"name\": \"shop\",\n  \"type\": \"module\"\n}\n"),
        ("node_modules/typescript/lib/lib.esnext.full.d.ts", library),
        ("src/typed.ts", typed),
        ("src/barrel.js", bytes_export),
        ("src/use.ts", "import { load } from './barrel.js';\n\nload().sort();\n"),
        ("src/script.js", "import { other } from './typed';\n\nother().sort();\n"),
    ];
    let warm = project(&files, "typescript.require-array-sort-compare\", \"javascript.require-array-sort-compare");
    assert!(found_in(&warm, "base").0.is_empty());
    for (name, path, text, expected) in [
        ("the JavaScript barrel exports the list", "src/barrel.js", list_export, ["use.ts"].as_slice()),
        ("it exports the bytes again", "src/barrel.js", bytes_export, [].as_slice()),
        ("the TypeScript function gives a list", "src/typed.ts", changed.as_str(), ["script.js"].as_slice()),
        ("it gives bytes again", "src/typed.ts", typed, [].as_slice()),
    ] {
        warm.write(path, text);
        assert_eq!(found_in(&warm, name).0, expected, "{name}");
    }
}

#[test]
fn an_added_file_analyses_only_the_units_that_can_read_its_language() {
    let files = [JVM.as_slice(), &[("tools/one.py", "def one():\n    return 1\n")]].concat();
    let warm = project(&files, &format!("{RULES}\", \"python.path-injection"));
    let (base, _) = found_in(&warm, "base");
    warm.write("tools/two.py", "class Failure(Exception):\n    pass\n");
    assert_eq!(found_in(&warm, "a Python file"), (base.clone(), 2), "the two Python files are analysed: the modules of the project changed");
    warm.write("src/main/java/shop/Extra.java", "package shop;\n\npublic class Extra {\n}\n");
    assert_eq!(found_in(&warm, "a Java file"), (base, JVM.len() + 1), "the Java and Kotlin files read its class, the Python files do not");
}
