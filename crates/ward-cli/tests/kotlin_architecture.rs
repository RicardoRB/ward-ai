//! The `ward.toml` architecture tables (layers, cycles, independence) over Kotlin sources, through
//! the real `ward` gate of the binary.
#![forbid(unsafe_code)]

use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const LEGACY_COUPON: &str = "src/main/kotlin/shop/legacy/Coupon.kt";
const DOMAIN_DISCOUNT: &str = "src/main/kotlin/shop/domain/Discount.kt";
const HEADER: &str = "version = 2\n[checks.ward]\nuses = \"ward\"\n";
const LAYERS: &str = "ward:architecture/layers";
const IMPORT_LINE: u64 = 3;

/// A temporary Kotlin Gradle project, removed when dropped.
struct Project(PathBuf);

impl Project {
    fn new() -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-kotlin-architecture-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(dir.join(".git")).expect("create");
        let project = Project(dir);
        project.write("build.gradle.kts", "");
        project
    }

    /// The project with a legacy coupon that imports a domain discount.
    fn shop() -> Project {
        let project = Project::new();
        project.write(DOMAIN_DISCOUNT, "package shop.domain\n\nclass Discount(val percent: Int)\n");
        project.write(LEGACY_COUPON, "package shop.legacy\n\nimport shop.domain.Discount\n\nclass Coupon(val d: Discount)\n");
        project
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }

    /// The architecture findings of `ward check` with the tables of `toml`, as (rule, file, line).
    fn run(&self, tables: &str) -> Vec<(String, String, u64)> {
        self.write("ward.toml", &format!("{HEADER}{tables}"));
        let output = Command::new(env!("CARGO_BIN_EXE_ward")).args(["check", "--format", "json"]).current_dir(&self.0).output().expect("run ward");
        let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
        let findings = report["checks"][0]["findings"].as_array().expect("findings");
        findings
            .iter()
            .filter(|finding| finding["rule"].as_str().is_some_and(|rule| rule.starts_with("ward:architecture/")))
            .map(|finding| (finding["rule"].as_str().expect("rule").to_owned(), finding["file"].as_str().expect("file").to_owned(), finding["line"].as_u64().expect("line")))
            .collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn layers(from: &[&str], forbidden: &[&str]) -> String {
    format!("[[checks.ward.layers]]\nfrom = {from:?}\nforbidden = {forbidden:?}\n")
}

fn finding(rule: &str, file: &str, line: u64) -> (String, String, u64) {
    (rule.to_owned(), file.to_owned(), line)
}

#[test]
fn a_kotlin_file_of_a_from_layer_that_imports_a_forbidden_layer_is_reported() {
    assert_eq!(Project::shop().run(&layers(&["legacy"], &["domain"])), [finding(LAYERS, LEGACY_COUPON, IMPORT_LINE)]);
}

#[test]
fn a_kotlin_test_source_is_not_checked() {
    let project = Project::shop();
    project.write("src/test/kotlin/shop/legacy/CouponTest.kt", "package shop.legacy\n\nimport shop.domain.Discount\n\nclass CouponTest(val d: Discount)\n");
    assert_eq!(project.run(&layers(&["legacy"], &["domain"])), [finding(LAYERS, LEGACY_COUPON, IMPORT_LINE)]);
}

#[test]
fn the_allowed_direction_of_a_kotlin_project_is_not_reported() {
    assert_eq!(Project::shop().run(&layers(&["domain"], &["legacy"])), []);
}

#[test]
fn the_hexagonal_boundary_that_init_writes_is_enforced_on_kotlin() {
    let (from, forbidden) = ward_cli::domain::init::layers("hexagonal", false);
    let project = Project::new();
    project.write("src/main/kotlin/shop/domain/Order.kt", "package shop.domain\n\nimport shop.adapter.Db\n\nclass Order(val d: Db)\n");
    project.write("src/main/kotlin/shop/adapter/Db.kt", "package shop.adapter\n\nclass Db\n");
    let from: Vec<&str> = from.iter().map(String::as_str).collect();
    let forbidden: Vec<&str> = forbidden.iter().map(String::as_str).collect();
    assert_eq!(project.run(&layers(&from, &forbidden)), [finding(LAYERS, "src/main/kotlin/shop/domain/Order.kt", IMPORT_LINE)]);
}

#[test]
fn a_kotlin_slice_cycle_is_reported() {
    let project = Project::shop();
    project.write(DOMAIN_DISCOUNT, "package shop.domain\n\nimport shop.legacy.Coupon\n\nclass Discount(val c: Coupon?)\n");
    let found = project.run("[checks.ward.cycles]\nroots = [\"src/main/kotlin/shop\"]\n");
    assert_eq!(found.iter().map(|(rule, file, _)| (rule.as_str(), file.as_str())).collect::<Vec<_>>(), [("ward:architecture/cycles", DOMAIN_DISCOUNT)]);
}

#[test]
fn a_kotlin_import_between_independent_modules_is_reported() {
    let found = Project::shop().run("[[checks.ward.independence]]\nmodules = [\"src/main/kotlin/shop/legacy\", \"src/main/kotlin/shop/domain\"]\n");
    assert_eq!(found.iter().map(|(rule, file, _)| (rule.as_str(), file.as_str())).collect::<Vec<_>>(), [("ward:architecture/independence", LEGACY_COUPON)]);
}
