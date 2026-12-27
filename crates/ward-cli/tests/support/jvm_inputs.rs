//! #1406: what the types of Java and Kotlin are read from besides the sources: the Java release
//! of the build file, the classpath list of `java-classpath`, the bytes of its jars and
//! directories, and the JDK of `JAVA_HOME`. A change of each is part of the cache key.

use super::{Project, configuration};
use crate::ward_run::parse_report;
use std::fs;
use std::path::Path;
use std::process::Command;
use ward_analysis_api::infrastructure::zip::stored_archive;

const CLOSEABLE: &str = "java/io/Closeable";
const MARK: &str = "Lorg/acme/CheckReturnValue;";
const RULES: &str = "java.close-resource\", \"kotlin.ignored-return-value";
const USE: &str = "package shop;\n\nimport org.acme.Res;\n\npublic class Use {\n    void run() {\n        Res res = new Res();\n    }\n}\n";
const RUN: &str = "package shop\n\nimport org.acme.Repo\n\nclass Run {\n    fun run(repo: Repo) {\n        repo.save()\n    }\n}\n";

fn utf(pool: &mut Vec<Vec<u8>>, text: &str) -> u16 {
    let length = u16::try_from(text.len()).expect("short");
    pool.push([[1].as_slice(), &length.to_be_bytes(), text.as_bytes()].concat());
    u16::try_from(pool.len()).expect("small")
}

fn class_name(pool: &mut Vec<Vec<u8>>, name: &str) -> u16 {
    let at = utf(pool, name);
    pool.push([[7].as_slice(), &at.to_be_bytes()].concat());
    u16::try_from(pool.len()).expect("small")
}

/// The public method `name` with the annotation `mark`, when it has one.
fn method(pool: &mut Vec<Vec<u8>>, (name, descriptor, mark): (&str, &str, Option<&str>)) -> Vec<u8> {
    let mut bytes: Vec<u8> = [1, utf(pool, name), utf(pool, descriptor), u16::from(mark.is_some())].iter().flat_map(|word| word.to_be_bytes()).collect();
    if let Some(mark) = mark {
        let (attribute, annotation) = (utf(pool, "RuntimeVisibleAnnotations"), utf(pool, mark));
        bytes.extend(attribute.to_be_bytes());
        bytes.extend(6_u32.to_be_bytes());
        // One annotation without values.
        bytes.extend([1, annotation, 0].iter().flat_map(|word: &u16| word.to_be_bytes()));
    }
    bytes
}

/// The class file of a public class `name`, with a constructor and, with `save`, a method
/// `save()` that carries the annotation when the flag holds.
fn class_file(name: &str, interface: Option<&str>, save: Option<bool>) -> Vec<u8> {
    let mut pool = Vec::new();
    let (this, base) = (class_name(&mut pool, name), class_name(&mut pool, "java/lang/Object"));
    let interfaces: Vec<u16> = interface.iter().map(|interface| class_name(&mut pool, interface)).collect();
    let mut methods = vec![method(&mut pool, ("<init>", "()V", None))];
    methods.extend(save.map(|marked| method(&mut pool, ("save", "()I", marked.then_some(MARK)))));
    let count = |length: usize| u16::try_from(length).expect("small").to_be_bytes();
    let mut bytes = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 52];
    bytes.extend(count(pool.len() + 1));
    bytes.extend(pool.concat());
    bytes.extend([0x21, this, base].iter().flat_map(|word| word.to_be_bytes()));
    bytes.extend(count(interfaces.len()));
    bytes.extend(interfaces.iter().flat_map(|word| word.to_be_bytes()));
    bytes.extend(count(0));
    bytes.extend(count(methods.len()));
    bytes.extend(methods.concat());
    bytes.extend(count(0));
    bytes
}

/// `org.acme.Res`, a resource with `resource`, and `org.acme.Repo`, whose `save()` asks for its
/// result with `marked`.
fn library(resource: bool, marked: bool) -> [(&'static str, Vec<u8>); 2] {
    [("org/acme/Res", class_file("org/acme/Res", resource.then_some(CLOSEABLE), None)), ("org/acme/Repo", class_file("org/acme/Repo", None, Some(marked)))]
}

fn write_bytes(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().expect("parent")).expect("create");
    fs::write(path, bytes).expect("write");
}

fn write_jar(path: &Path, classes: &[(&str, Vec<u8>)], suffix: &str) {
    let names: Vec<String> = classes.iter().map(|(name, _)| format!("{name}{suffix}")).collect();
    let entries: Vec<(&str, &[u8])> = names.iter().zip(classes).map(|(name, (_, bytes))| (name.as_str(), bytes.as_slice())).collect();
    write_bytes(path, &stored_archive(&entries));
}

/// The names of the files with a finding when `ward check` runs in `project`, with `home` as
/// `JAVA_HOME` when given, after checking that a cold run agrees.
fn found(project: &Project, home: Option<&Path>, step: &str) -> Vec<String> {
    let run = |dir: &Path| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ward"));
        command.args(["check", "--format", "json", "--max-findings", "0"]).current_dir(dir).env_remove("WARD_JOBS");
        if let Some(home) = home {
            command.env("JAVA_HOME", home);
        }
        let out = command.output().expect("run ward");
        let report = parse_report(&String::from_utf8_lossy(&out.stdout), &String::from_utf8_lossy(&out.stderr));
        let findings = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}"));
        let mut files: Vec<String> = findings.iter().map(|finding| finding["file"].as_str().expect("file").rsplit(['/', '\\']).next().expect("name").to_owned()).collect();
        files.sort();
        files
    };
    let warm = run(&project.0);
    assert_eq!(warm, run(&project.cold().0), "{step}: warm and cold differ");
    warm
}

fn project(extra: &[(&str, &str)]) -> Project {
    let sources = [("src/main/java/shop/Use.java", USE), ("src/main/kotlin/shop/Run.kt", RUN)];
    let project = Project::new(&[sources.as_slice(), extra].concat());
    for (path, text) in &configuration("**/*", RULES) {
        project.write(path, text);
    }
    project
}

#[test]
fn the_java_classpath_list_and_the_classes_it_names_are_part_of_the_cache_key() {
    let warm = project(&[("classpath.txt", "lib/a.jar\n")]);
    let settings = fs::read_to_string(warm.0.join("ward.toml")).expect("settings");
    warm.write("ward.toml", &settings.replace("uses = \"ward\"\n", "uses = \"ward\"\njava-classpath = \"classpath.txt\"\n"));
    let jar = warm.0.join("lib").join("a.jar");
    write_jar(&jar, &library(true, true), ".class");
    write_jar(&warm.0.join("lib").join("b.jar"), &library(false, false), ".class");
    let both = ["Run.kt", "Use.java"];
    assert_eq!(found(&warm, None, "base"), both);
    write_jar(&jar, &library(false, false), ".class");
    assert!(found(&warm, None, "other bytes in the jar").is_empty());
    write_jar(&jar, &library(true, true), ".class");
    assert_eq!(found(&warm, None, "the bytes back"), both);
    warm.write("classpath.txt", "lib/b.jar\n");
    assert!(found(&warm, None, "another jar in the list").is_empty());
    let classes = warm.0.join("lib").join("classes").join("org").join("acme");
    let write_classes = |resource: bool| {
        for (name, bytes) in library(resource, resource) {
            write_bytes(&classes.join(format!("{}.class", name.rsplit('/').next().expect("name"))), &bytes);
        }
    };
    write_classes(true);
    warm.write("classpath.txt", "lib/classes\n");
    assert_eq!(found(&warm, None, "a directory in the list"), both);
    write_classes(false);
    assert!(found(&warm, None, "other bytes in the directory").is_empty());
}

/// `HttpClient` is closeable since Java 21.
#[test]
fn the_java_release_of_the_build_file_is_part_of_the_cache_key() {
    let pom = |release: u32| format!("<project><properties><maven.compiler.release>{release}</maven.compiler.release></properties></project>\n");
    let client = "package shop;\n\nimport java.net.http.HttpClient;\n\npublic class Client {\n    void run() {\n        HttpClient client = HttpClient.newHttpClient();\n    }\n}\n";
    let warm = Project::new(&[("pom.xml", pom(17).as_str()), ("src/main/java/shop/Client.java", client)]);
    for (path, text) in &configuration("**/*.java", "java.close-resource") {
        warm.write(path, text);
    }
    assert!(found(&warm, None, "release 17").is_empty());
    warm.write("pom.xml", &pom(21));
    assert_eq!(found(&warm, None, "release 21"), ["Client.java"]);
    warm.write("pom.xml", &pom(17));
    assert!(found(&warm, None, "release 17 again").is_empty());
}

/// A JDK home in `dir` with the image of the JDK of `JAVA_HOME` and a `ct.sym` that declares the
/// library of `releases`, each a release letter and its two flags.
#[cfg(unix)]
fn jdk_home(dir: &Path, jdk: &Path, releases: &[(&str, bool)]) {
    fs::create_dir_all(dir.join("lib")).expect("lib");
    std::os::unix::fs::symlink(jdk.join("lib").join("modules"), dir.join("lib").join("modules")).expect("link the image");
    fs::copy(jdk.join("release"), dir.join("release")).expect("release file");
    let classes: Vec<(String, Vec<u8>)> = releases
        .iter()
        .flat_map(|(letter, declared)| library(*declared, *declared).map(|(name, bytes)| (format!("{letter}/java.base/{name}"), bytes)))
        .collect();
    let named: Vec<(&str, Vec<u8>)> = classes.iter().map(|(name, bytes)| (name.as_str(), bytes.clone())).collect();
    write_jar(&dir.join("lib").join("ct.sym"), &named, ".sig");
}

/// Two JDK homes whose `ct.sym` differ stand for two JDKs, and `H` and `L` are how `ct.sym` names
/// releases 17 and 21. Without `JAVA_HOME` there is no image to link, and nothing runs.
#[cfg(unix)]
#[test]
fn the_jdk_of_java_home_and_its_release_signatures_are_part_of_the_cache_key() {
    let Some(jdk) = std::env::var_os("JAVA_HOME").map(std::path::PathBuf::from) else {
        eprintln!("skipped: JAVA_HOME is not set");
        return;
    };
    let pom = |release: u32| format!("<project><properties><maven.compiler.release>{release}</maven.compiler.release></properties></project>\n");
    let warm = project(&[("pom.xml", pom(17).as_str())]);
    let (first, second) = (warm.0.join(".jdks").join("first"), warm.0.join(".jdks").join("second"));
    jdk_home(&first, &jdk, &[("H", true), ("L", false)]);
    jdk_home(&second, &jdk, &[("H", false), ("L", false)]);
    let both = ["Run.kt", "Use.java"];
    assert_eq!(found(&warm, Some(&first), "the first JDK"), both);
    assert!(found(&warm, Some(&second), "another JDK").is_empty());
    assert_eq!(found(&warm, Some(&first), "the first JDK again"), both);
    warm.write("pom.xml", &pom(21));
    assert!(found(&warm, Some(&first), "another release").is_empty());
}
