//! #1285: checkouts of one project share an analysis cache folder, a differing file is analysed
//! again, and without a setting the cache stays under the project's `.ward/cache`.
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const FILES: [(&str, &str); 3] = [
    ("ward.toml", "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.py\"]\n"),
    ("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"python.path-injection\"]\n"),
    ("a.py", "from flask import request\n\n\ndef read():\n    return open(request.args.get(\"file\")).read()\n"),
];
const SECOND_FILE: &str = "def other():\n    return 1\n";

struct Checkout(PathBuf);

impl Checkout {
    fn new(extra: &str) -> Checkout {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-shared-cache-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(&root).expect("create");
        for (path, text) in FILES {
            fs::write(root.join(path), text).expect("write");
        }
        fs::write(root.join("b.py"), extra).expect("write");
        Checkout(root)
    }

    /// The findings and the files analysed and read from the cache.
    fn check(&self, shared: Option<&PathBuf>) -> (String, usize, usize) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ward"));
        command.args(["--verbose", "check", "--format", "json", "--max-findings", "0"]).current_dir(&self.0).env_remove("WARD_JOBS").env_remove("WARD_CACHE_DIR");
        if let Some(shared) = shared {
            command.env("WARD_CACHE_DIR", shared);
        }
        let out = command.output().expect("run ward");
        let stderr = String::from_utf8(out.stderr).expect("utf-8");
        let count = |name: &str| -> usize {
            let event = stderr.lines().find(|line| line.contains("event=cache-run")).unwrap_or_else(|| panic!("no cache-run event: {stderr}"));
            event.split(name).nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|number| number.parse().ok()).unwrap_or_else(|| panic!("{name}: {event}"))
        };
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("JSON: {stderr}"));
        (report["checks"][0]["findings"].to_string(), count("analyzed="), count("cached="))
    }
}

impl Drop for Checkout {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn shared_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("ward-shared-folder-{name}-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&folder));
    folder
}

#[test]
fn a_second_checkout_reads_every_file_the_first_one_analysed() {
    let shared = shared_folder("same");
    let (first, second) = (Checkout::new(SECOND_FILE), Checkout::new(SECOND_FILE));
    let (found, analysed, _) = first.check(Some(&shared));
    assert!(found.contains("path-injection") && analysed > 0, "{found}");
    let (again, analysed, cached) = second.check(Some(&shared));
    assert_eq!((again, analysed), (found, 0), "the second checkout analyses nothing and reports the same findings");
    assert!(cached > 0);
    assert!(!second.0.join(".ward/cache/analysis").exists(), "the shared folder is used, not the checkout's");
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(shared));
}

#[test]
fn a_file_that_differs_is_analysed_again_and_keeps_its_own_findings() {
    let shared = shared_folder("differs");
    let (first, second) = (Checkout::new(SECOND_FILE), Checkout::new("from flask import request\n\n\ndef other():\n    return open(request.args.get(\"name\")).read()\n"));
    let (before, _, _) = first.check(Some(&shared));
    let (after, analysed, cached) = second.check(Some(&shared));
    assert_eq!(analysed, 1, "only the differing file is analysed");
    assert!(cached >= 1);
    assert_ne!(before, after);
    assert!(after.matches("path-injection").count() > before.matches("path-injection").count(), "{after}");
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(shared));
}

#[test]
fn without_a_setting_the_cache_stays_under_the_project() {
    let project = Checkout::new(SECOND_FILE);
    project.check(None);
    assert!(project.0.join(".ward/cache/analysis").is_dir());
}

#[test]
fn the_cache_table_of_ward_toml_names_the_folder_and_the_variable_wins() {
    let project = Checkout::new(SECOND_FILE);
    let configured = fs::read_to_string(project.0.join("ward.toml")).expect("read");
    fs::write(project.0.join("ward.toml"), format!("{configured}\n[cache]\ndirectory = \"shared/cache\"\n")).expect("write");
    project.check(None);
    assert!(project.0.join("shared/cache/analysis").is_dir() && !project.0.join(".ward/cache/analysis").exists());
    let variable = shared_folder("variable");
    project.check(Some(&variable));
    assert!(variable.join("analysis").is_dir());
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(variable));
}

/// A project of several languages whose analysis reads layouts and manifests (source roots, packages,
/// a Cargo package), so a checkout-specific value in any key would show as a miss.
fn polyglot() -> Checkout {
    let project = Checkout::new(SECOND_FILE);
    let files = [
        ("ward-rules.toml", "version = 1\n\n[select]\npreset = \"strict\"\n"),
        ("src/main/java/p/A.java", "package p;\npublic class A { public String f(String s) { return s.trim(); } }\n"),
        ("web/package.json", "{\"name\":\"x\",\"version\":\"1.0.0\"}\n"),
        ("web/tsconfig.json", "{\"compilerOptions\":{\"strict\":true}}\n"),
        ("web/src/a.ts", "import { b } from \"./b\";\nexport function a(x: string): string { return b(x); }\n"),
        ("web/src/b.ts", "export function b(x: string): string { return x.trim(); }\n"),
        ("rs/Cargo.toml", "[package]\nname = \"x\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("rs/src/lib.rs", "pub fn a(x: &str) -> usize { b(x) }\nfn b(x: &str) -> usize { x.len() }\n"),
        ("cs/C.cs", "public class C { public int F(string s) { return s.Length; } }\n"),
    ];
    for (path, text) in files {
        let target = project.0.join(path);
        fs::create_dir_all(target.parent().expect("parent")).expect("create");
        fs::write(target, text).expect("write");
    }
    let configured = fs::read_to_string(project.0.join("ward.toml")).expect("read");
    fs::write(project.0.join("ward.toml"), configured.replace("[\"**/*.py\"]", "[\"**\"]")).expect("write");
    project
}

#[test]
fn checkouts_of_a_project_in_several_languages_share_every_entry() {
    let shared = shared_folder("polyglot");
    let (first, second) = (polyglot(), polyglot());
    let (found, analysed, _) = first.check(Some(&shared));
    let entries = || fs::read_dir(shared.join("analysis")).expect("list").count();
    let written = entries();
    assert!(analysed > 3 && written > analysed, "{analysed} analysed, {written} entries");
    let (again, analysed, cached) = second.check(Some(&shared));
    assert_eq!((again, analysed), (found, 0), "{cached} read from the cache");
    assert_eq!(entries(), written, "the second checkout adds no entry: every stage key is the same too");
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(shared));
}

#[test]
fn a_member_project_uses_the_cache_folder_of_the_repository_configuration() {
    let repository = Checkout::new(SECOND_FILE);
    let write = |path: &str, text: &str| {
        let target = repository.0.join(path);
        fs::create_dir_all(target.parent().expect("parent")).expect("create");
        fs::write(target, text).expect("write");
    };
    write("package.json", "{\"name\":\"r\",\"private\":true,\"workspaces\":[\"apps/*\"]}");
    write("turbo.json", "{\"tasks\":{\"build\":{}}}");
    write("apps/web/package.json", "{\"name\":\"web\",\"version\":\"1.0.0\"}");
    write("apps/web/tsconfig.json", "{\"compilerOptions\":{\"strict\":true}}");
    write("apps/web/src/a.ts", "export function a(x: string): string { return x.trim(); }\n");
    let member = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.ts\"]\n";
    write("apps/web/ward.toml", member);
    write("apps/web/ward-rules.toml", "version = 1\n\n[select]\npreset = \"strict\"\n");
    let root = fs::read_to_string(repository.0.join("ward.toml")).expect("read");
    write("ward.toml", &format!("{root}\n[cache]\ndirectory = \"shared/cache\"\nmax-size-mib = 7\n"));
    let output = Command::new(env!("CARGO_BIN_EXE_ward")).args(["--verbose", "check", "--format", "json"]).current_dir(&repository.0).env_remove("WARD_CACHE_DIR").output().expect("run ward");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("event=analysis-cache-open shared=true max_size_mib=7"), "{stderr}");
    assert!(repository.0.join("shared/cache/analysis").is_dir(), "{stderr}");
    assert!(!repository.0.join("apps/web/.ward/cache").exists(), "the member does not keep a cache of its own");
}
