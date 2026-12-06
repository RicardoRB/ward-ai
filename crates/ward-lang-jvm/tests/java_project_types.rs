//! The native Java type facts of every syntax node of the `App.java` of each folder under
//! `types/java/projects`, compared with the facts 0.12.4's `NativeJvmTypeFacts` gives the same file
//! over the same JDK (the `App.facts` beside it). The Java file uses the classes of the Kotlin and
//! Java files of the same folder, which 0.12.x found by package in the source roots; where two files
//! declare one class, the one 0.12.x read wins. Every line of 0.12.4 must be there unchanged; the
//! port adds only the facts of [`ADDED`].
#[path = "common/facts_dump.rs"]
mod facts_dump;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

const UNIT: &str = "src/App.java";

/// The facts the port gives beyond 0.12.4, so that the Java rule fixtures pass from native facts
/// (#1047): a `type=` on a written type, and a `type=` on a class declaration.
const ADDED: [&str; 2] = ["the type of a written type", "the type of a class declaration"];
/// The nodes of a written type: a span inside one of them may be typed.
const WRITTEN_TYPES: [&str; 2] = ["typeType", "typeTypeOrVoid"];
/// The nodes of a class declaration, with and without its modifiers.
const CLASS_DECLARATIONS: [&str; 6] = ["typeDeclaration", "classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration", "annotationTypeDeclaration"];
/// The facts that follow from a type, which an added type brings along.
const OF_A_TYPE: [&str; 3] = ["type", "shape", "members"];

/// The kinds of each node of `node` and of the nodes around it, by span key.
fn kinds(node: &SyntaxNode, around: &[String], out: &mut BTreeMap<String, BTreeSet<String>>) {
    let mut chain = around.to_vec();
    chain.push(node.kind.clone());
    out.entry(UnitTypeFacts::key(&node.span)).or_default().extend(chain.iter().cloned());
    node.children.iter().for_each(|part| kinds(part, &chain, out));
}

/// The lines of a dump by span key.
fn by_key(dump: &str) -> BTreeMap<String, String> {
    dump.lines().filter_map(|line| line.split_once(" | ").map(|(key, _)| (key.to_owned(), line.to_owned()))).collect()
}

/// The names of the facts of a line, as `type` of ` | type=...`.
fn facts_of(line: &str) -> Vec<&str> {
    line.split(" | ").skip(1).filter_map(|part| part.split_once('=').map(|(name, _)| name)).collect()
}

/// The line without the `type=` that follows its key, if it has one there.
fn without_type(line: &str) -> Option<String> {
    let (key, rest) = line.split_once(" | type=")?;
    let (_, tail) = rest.split_once(" | ")?;
    Some(format!("{key} | {tail}"))
}

/// What in `found` is not 0.12.4's `expected` or one of [`ADDED`], over the node kinds `kinds`.
fn unexplained(expected: &str, found: &str, kinds: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let (expected, found) = (by_key(expected), by_key(found));
    let within = |key: &str, names: &[&str]| kinds.get(key).is_some_and(|all| names.iter().any(|name| all.contains(*name)));
    let mut wrong = Vec::new();
    for (key, line) in &expected {
        let declared = within(key, &CLASS_DECLARATIONS) && found.get(key).is_some_and(|got| without_type(got).as_ref() == Some(line));
        if found.get(key) != Some(line) && !declared {
            wrong.push(format!("- {line}\n+ {}", found.get(key).map_or("(missing)", String::as_str)));
        }
    }
    for (key, line) in found.iter().filter(|(key, _)| !expected.contains_key(*key)) {
        if !(within(key, &WRITTEN_TYPES) && facts_of(line).iter().all(|name| OF_A_TYPE.contains(name))) {
            wrong.push(format!("+ {line}"));
        }
    }
    wrong
}

/// The facts of the `App.java` of the project folder `project`, with the node kinds of its tree.
fn dump(project: &Path) -> (String, BTreeMap<String, BTreeSet<String>>) {
    let unit = SourceUnit::new(UNIT, AnalysisLanguage::Java, fs::read_to_string(project.join("App.java")).expect("source")).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let mut java = BTreeMap::new();
    facts_dump::sources(project, AnalysisLanguage::Java, &JavaFrontend, &mut java);
    java.retain(|path, _| !path.ends_with("/App.java"));
    java.insert(UNIT.to_owned(), tree.clone());
    let mut kotlin = BTreeMap::new();
    facts_dump::sources(project, AnalysisLanguage::Kotlin, &KotlinFrontend, &mut kotlin);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(java, &kotlin);
    let mut found = BTreeMap::new();
    kinds(&tree, &[], &mut found);
    (facts_dump::dump(&facts, &unit, &tree), found)
}

#[test]
fn every_project_gives_the_facts_of_0_12_4() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-lang-jvm/src/test/resources/types/java/projects");
    let mut projects: Vec<_> = fs::read_dir(folder).expect("projects").filter_map(|entry| Some(entry.ok()?.path())).collect();
    projects.sort();
    let differing: Vec<String> = projects
        .iter()
        .filter_map(|project| {
            let expected = fs::read_to_string(project.join("App.facts")).expect("golden");
            let (found, kinds) = dump(project);
            let wrong = unexplained(&expected, &found, &kinds);
            (!wrong.is_empty()).then(|| format!("{} (beyond {ADDED:?}):\n{}", project.display(), wrong.join("\n")))
        })
        .collect();
    assert!(!projects.is_empty() && differing.is_empty(), "{} of {} projects differ:\n{}", differing.len(), projects.len(), differing.join("\n"));
}
