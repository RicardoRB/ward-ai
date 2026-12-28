//! #1406: the project-wide pass of the taint rules reads slim graphs. Every taint rule of every
//! language runs here on its fixtures with the dependencies of the gate, so that the engine's
//! verify mode computes the pass over the slim graphs and over the full ones and fails, naming the
//! rule, when they differ. The fixture tests of the language crates link no files, so they never
//! run that pass, except for Python.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_cli::infrastructure::analysis::bundled_toolkit;

const LANGUAGES: [(AnalysisLanguage, &str); 8] = [
    (AnalysisLanguage::Java, "java"),
    (AnalysisLanguage::Kotlin, "kotlin"),
    (AnalysisLanguage::Python, "python"),
    (AnalysisLanguage::TypeScript, "typescript"),
    (AnalysisLanguage::JavaScript, "javascript"),
    (AnalysisLanguage::Swift, "swift"),
    (AnalysisLanguage::CSharp, "csharp"),
    (AnalysisLanguage::Rust, "rust"),
];

/// The sources of the fixture folder `dir`: its files that are not expectations.
fn sources(dir: &Path, language: AnalysisLanguage) -> Vec<SourceUnit> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir).expect("fixtures").map(|entry| entry.expect("entry").path()).collect();
    files.sort();
    files
        .iter()
        .filter(|file| file.is_file() && !file.extension().is_some_and(|extension| extension == "txt" || extension == "json"))
        .map(|file| {
            let name = file.file_name().expect("name").to_string_lossy();
            SourceUnit::new(name.as_ref(), language, fs::read_to_string(file).expect("source")).expect("unit")
        })
        .collect()
}

/// Runs the taint `rule` over the fixtures in `dir`; how many findings it gave.
fn run(rule: &RuleDefinition, dir: &Path, language: AnalysisLanguage) -> usize {
    let toolkit = bundled_toolkit();
    let units = sources(dir, language);
    let dependencies = toolkit.dependencies.iter().flat_map(|adapters| adapters.for_project(dir, &units)).collect();
    let engine = toolkit.engine.clone().with_dependencies(dependencies);
    engine.run(&units, &toolkit.frontends, std::slice::from_ref(rule)).findings().len()
}

#[test]
fn the_project_pass_gives_over_slim_graphs_what_it_gives_over_full_ones_for_every_taint_fixture() {
    let rules = bundled_toolkit().catalog;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("testdata").join("rules");
    for (language, folder) in LANGUAGES {
        let (mut checked, mut found) = (0, 0);
        for rule in rules.iter().filter(|rule| rule.capability() == RuleCapability::Taint && rule.languages().contains(&language)) {
            let dir = fixtures.join(folder).join(rule.id().rsplit('/').next().expect("name"));
            if dir.is_dir() {
                checked += 1;
                found += run(rule, &dir, language);
            }
        }
        // A language whose injection rules read one file only has no taint rule and no project pass.
        let linked = !matches!(language, AnalysisLanguage::Swift | AnalysisLanguage::Rust);
        assert!((checked > 0 || !linked) && (found > 0 || checked == 0), "{folder}: {checked} taint rules ran on their fixtures and found {found} flows");
        println!("language={folder} taint_rules={checked} findings={found}");
    }
}

/// The places of the findings of `rule` over `files`, linked by the dependencies of the gate, so
/// that the project pass of the rules runs and verify mode compares it.
fn linked(rule: &str, language: AnalysisLanguage, name: &str, files: &[(&str, &str)]) -> Vec<(String, usize)> {
    let dir = std::env::temp_dir().join(format!("ward-linked-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("create");
    files.iter().for_each(|(path, text)| fs::write(dir.join(path), text).expect("write"));
    let toolkit = bundled_toolkit();
    let units = sources(&dir, language);
    let dependencies = toolkit.dependencies.iter().flat_map(|adapters| adapters.for_project(&dir, &units)).collect();
    let engine = toolkit.engine.clone().with_dependencies(dependencies);
    let rules: Vec<RuleDefinition> = toolkit.catalog.iter().filter(|found| found.id() == rule).cloned().collect();
    assert_eq!(rules.len(), 1, "{rule}");
    let found = engine.run(&units, &toolkit.frontends, &rules);
    fs::remove_dir_all(&dir).expect("remove");
    found.findings().iter().map(|finding| (finding.file().unwrap_or_default().to_owned(), finding.line().unwrap_or_default())).collect()
}

/// A key that a lookup accepted into a collection of the program, and that was checked for null,
/// is one of its keys, also in a method that another file calls.
#[test]
fn a_membership_vouches_for_the_checked_key_in_a_method_that_another_file_calls() {
    let known = "import * as fs from 'fs';\n\nlet knownNames: Map<string, string> | null = null;\n\nasync function loadKnown() {\n  if (knownNames === null) {\n    knownNames = new Map<string, string>();\n    for (const name of ['a', 'b']) {\n      knownNames.set(name, 'x');\n    }\n  }\n  return knownNames;\n}\n\nconst lookupKnown = async (key: string) => {\n  const known = await loadKnown();\n  if (known.has(key)) {\n    return known.get(key) ?? null;\n  }\n  return null;\n};\n\nexport async function readKnown(req) {\n  const key = req.query.key;\n  const found = await lookupKnown(key);\n  if (!found) {\n    return null;\n  }\n  return fs.readFileSync('public/' + key);\n}\n";
    let web = "import { readKnown } from './known';\n\nexport function handle(req) {\n  return readKnown(req);\n}\n";
    let rule = "ward:typescript/path-traversal";
    assert_eq!(linked(rule, AnalysisLanguage::TypeScript, "member", &[("known.ts", known), ("web.ts", web)]), []);
    let unchecked = known.replace("  if (!found) {\n    return null;\n  }\n", "");
    assert_ne!(linked(rule, AnalysisLanguage::TypeScript, "unchecked", &[("known.ts", &unchecked), ("web.ts", web)]), []);
}

/// A check of another file that returns whether the host of a URL is the request's own.
#[test]
fn a_validated_return_of_another_file_cleans_what_the_caller_checked() {
    let guards = "from urllib.parse import urljoin, urlparse\n\nfrom flask import request\n\n\ndef same_host(target):\n    own = urlparse(request.host_url)\n    joined = urlparse(urljoin(request.host_url, target))\n    return joined.scheme in (\"http\", \"https\") and own.netloc == joined.netloc\n";
    let web = "from flask import redirect, request\n\nfrom guards import same_host\n\n\ndef go():\n    target = request.args.get(\"next\")\n    if not same_host(target):\n        return redirect(\"/\")\n    return redirect(target)\n";
    let rule = "ward:python/untrusted-redirect";
    assert_eq!(linked(rule, AnalysisLanguage::Python, "validated", &[("guards.py", guards), ("web.py", web)]), []);
    let unchecked = web.replace("    if not same_host(target):\n        return redirect(\"/\")\n", "");
    assert_ne!(linked(rule, AnalysisLanguage::Python, "unvalidated", &[("guards.py", guards), ("web.py", &unchecked)]), []);
}
