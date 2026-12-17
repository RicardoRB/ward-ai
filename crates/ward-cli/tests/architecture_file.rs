//! `ward-architecture.toml` against what is published about it: the schema under
//! `website/public/schemas/` names exactly the keys the reader accepts, and the JSON and SARIF
//! reports of `check` carry a rule's finding with its name, reason, file and line.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_engine::domain::rule::architecture::ConstraintKind;

const DEPENDENCIES: &str = "ward:architecture/dependencies";
const UNIQUENESS: &str = "ward:architecture/unique-annotation-value";
const REASON: &str = "the domain must not know its adapters";

struct Project(PathBuf);

impl Project {
    fn new(architecture: &str) -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-architecture-file-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&root);
        let project = Project(root);
        project.write("ward.toml", "version = 2\n[checks.ward]\nuses = \"ward\"\n");
        project.write("ward-architecture.toml", architecture);
        project
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, text).expect("write");
    }

    fn ward(&self, args: &[&str]) -> (String, Option<i32>) {
        let output = Command::new(env!("CARGO_BIN_EXE_ward")).args(args).arg("-C").arg(&self.0).env("WARD_NO_UPDATE_CHECK", "1").output().expect("ward runs");
        (format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)), output.status.code())
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn schema() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../website/public/schemas/ward-architecture.schema.json");
    serde_json::from_str(&fs::read_to_string(path).expect("schema")).expect("schema is JSON")
}

fn keys(object: &serde_json::Value) -> BTreeSet<String> {
    object["properties"].as_object().expect("properties").keys().cloned().collect()
}

/// The keys the reader names when it rejects an unknown key, in `unknown key; expected [...]`.
fn accepted(report: &str, at: &str) -> BTreeSet<String> {
    let line = report.lines().find(|line| line.contains(at) && line.contains("unknown key; expected [")).unwrap_or_else(|| panic!("no unknown-key problem at {at}: {report}"));
    let list = line.rsplit_once("expected [").expect("list").1.trim_end_matches(']');
    list.split(", ").map(str::to_owned).collect()
}

fn constraint_keys() -> BTreeSet<String> {
    ConstraintKind::ALL.iter().map(|kind| kind.key().to_owned()).collect()
}

#[test]
fn the_schema_names_exactly_the_keys_the_reader_accepts() {
    let project = Project::new(
        "version = 1\nunknown = 1\n[[rule]]\nname = \"r\"\nunknown = 1\nselect = { directories = [\"a\"], unknown = 1 }\nmust-not-depend-on = { directories = [\"b\"] }\nbecause = \"x\"\n",
    );
    project.write("a/x.py", "x = 1\n");
    let (report, _) = project.ward(&["check", "--gate", "ward"]);
    let schema = schema();
    assert_eq!(keys(&schema), accepted(&report, "ward-architecture.toml: unknown:"));
    assert_eq!(keys(&schema["$defs"]["rule"]), accepted(&report, "rule 'r' unknown:"));
    assert_eq!(keys(&schema["$defs"]["selector"]), accepted(&report, "rule 'r' select.unknown:"));
    assert!(constraint_keys().is_subset(&keys(&schema["$defs"]["rule"])));
}

#[test]
fn every_constraint_is_one_of_the_choices_of_a_rule() {
    let schema = schema();
    let required: BTreeSet<String> = schema["$defs"]["rule"]["oneOf"]
        .as_array()
        .expect("oneOf")
        .iter()
        .flat_map(|choice| choice["required"].as_array().expect("required").iter().filter_map(|key| key.as_str().map(str::to_owned)))
        .collect();
    assert_eq!(required, constraint_keys());
}

fn violating() -> Project {
    let project = Project::new(&format!(
        "version = 1\n\n[[rule]]\nname = \"domain-is-pure\"\nselect = {{ directories = [\"domain\"] }}\nmust-not-depend-on = {{ directories = [\"infrastructure\"] }}\nbecause = \"{REASON}\"\n"
    ));
    project.write("src/main/java/shop/domain/Order.java", "package shop.domain;\n\nimport shop.infrastructure.Db;\n\npublic class Order {}\n");
    project.write("src/main/java/shop/infrastructure/Db.java", "package shop.infrastructure;\n\npublic class Db {}\n");
    project
}

#[test]
fn the_json_report_carries_the_file_line_name_and_reason_of_the_finding() {
    let (report, code) = violating().ward(&["check", "--format", "json"]);
    assert_eq!(code, Some(1), "{report}");
    let start = report.find('{').expect("a JSON document");
    let json: serde_json::Value = serde_json::Deserializer::from_str(&report[start..]).into_iter().next().expect("document").expect("JSON");
    let finding = json["checks"][0]["findings"].as_array().expect("findings").iter().find(|finding| finding["rule"] == DEPENDENCIES).unwrap_or_else(|| panic!("no {DEPENDENCIES} finding: {report}")).clone();
    assert_eq!(finding["file"], "src/main/java/shop/domain/Order.java");
    assert_eq!(finding["line"], 3);
    let message = finding["message"].as_str().expect("message");
    assert!(message.starts_with("domain-is-pure: ") && message.ends_with(REASON), "{message}");
}

#[test]
fn the_sarif_report_carries_the_rule_id_name_and_reason() {
    let (report, code) = violating().ward(&["check", "--format", "sarif"]);
    assert_eq!(code, Some(1), "{report}");
    for text in [DEPENDENCIES, "domain-is-pure: ", REASON] {
        assert!(report.contains(text), "{text} not in {report}");
    }
}

fn unique_project() -> Project {
    let project = Project::new(
        "version = 1\n\n[[rule]]\nname = \"one-entity-per-table\"\nselect = { paths = [\"src/**\"] }\nunique-annotation-value = { annotation = \"Table\", attribute = \"name\", requires-annotation = \"Entity\", default-class-name = true }\nbecause = \"a table has one owner\"\n",
    );
    project.write("src/main/java/shop/Names.java", "package shop;\n\npublic class Names {\n    public static final String CLICK = \"click\";\n}\n");
    project.write("src/main/java/shop/ClickJpaEntity.java", "package shop;\n\nimport jakarta.persistence.Entity;\nimport jakarta.persistence.Table;\n\n@Entity\n@Table(name = \"click\")\npublic class ClickJpaEntity {}\n");
    project.write("src/main/java/shop/ClickStatsEntity.java", "package shop;\n\nimport javax.persistence.Entity;\nimport javax.persistence.Table;\n\n@Entity\n@Table(name = Names.CLICK)\npublic class ClickStatsEntity {}\n");
    project
}

#[test]
fn two_entities_of_one_table_fail_the_gate_and_name_the_table() {
    let project = unique_project();
    let (report, code) = project.ward(&["check", "--format", "json"]);
    assert_eq!(code, Some(1), "{report}");
    let start = report.find('{').expect("a JSON document");
    let json: serde_json::Value = serde_json::Deserializer::from_str(&report[start..]).into_iter().next().expect("document").expect("JSON");
    let findings: Vec<&serde_json::Value> = json["checks"][0]["findings"].as_array().expect("findings").iter().filter(|finding| finding["rule"] == UNIQUENESS).collect();
    let files: BTreeSet<&str> = findings.iter().filter_map(|finding| finding["file"].as_str()).collect();
    assert_eq!(files, BTreeSet::from(["src/main/java/shop/ClickJpaEntity.java", "src/main/java/shop/ClickStatsEntity.java"]), "{report}");
    assert!(findings.iter().all(|finding| finding["message"].as_str().is_some_and(|message| message.contains("value \"click\"") && message.ends_with("a table has one owner"))), "{report}");
}

#[test]
fn distinct_tables_pass_the_unique_annotation_value_rule() {
    let project = unique_project();
    project.write("src/main/java/shop/ClickStatsEntity.java", "package shop;\n\n@Entity\npublic class ClickStatsEntity {}\n");
    let (report, _) = project.ward(&["check", "--format", "json"]);
    assert!(!report.contains(UNIQUENESS), "{report}");
}

#[test]
fn a_double_star_between_folders_also_selects_the_files_with_no_folder_there() {
    let project = Project::new("version = 1\n\n[[rule]]\nname = \"probe\"\nselect = { paths = [\"**/src/main/java/x/api/**/App.java\"] }\nfile-name = \"Nope*\"\nbecause = \"probe\"\n");
    project.write("m/src/main/java/x/api/App.java", "package x.api;\n\npublic class App {}\n");
    let (report, code) = project.ward(&["check", "--format", "json"]);
    assert_eq!(code, Some(1), "{report}");
    assert!(!report.contains("selects no file"), "{report}");
    assert!(report.contains("m/src/main/java/x/api/App.java"), "{report}");
}
