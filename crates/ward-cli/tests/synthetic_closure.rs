//! A TypeScript project of a chain of files, each importing the next, so that every file reaches
//! all the files after it and no two files share a closure (#1300). Each file builds what the
//! taint rules share from the files it reaches, so a cost that grows with the closure of each file
//! grows with the square of the chain. `WARD_SYNTHETIC_FILES=<n>` sets the length of the chain to
//! time the run: the default is short enough for a test.
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_cli::application::analysis::DependencyAdapters;
use ward_cli::infrastructure::analysis::{NodeDependencyAdapters, bundled_toolkit};

const RULE: &str = "ward:typescript/path-traversal";
const DEFAULT_FILES: usize = 40;

/// The source of file `at` of a chain of `count` files. `m0000` passes a request value to `m0001`,
/// which reads the file; `m0001` imports nothing. The files from `m0002` on each import the next
/// and pass their argument on, so file `at` reaches all the files after it.
fn source(at: usize, count: usize) -> String {
    let sink = "import fs from 'fs';\n\nexport function run(name: string) {\n  return fs.readFileSync('data/' + name);\n}\n";
    match at {
        0 => "import { run as read } from './m0001';\n\nexport function handle(req, res) {\n  res.send(read(req.query.file));\n}\n".to_owned(),
        1 => sink.to_owned(),
        _ if at + 1 == count => "export function run(name: string) {\n  return name + 'end';\n}\n".to_owned(),
        _ => format!("import {{ run as pass }} from './m{:04}';\n\nexport function run(name: string) {{\n  return pass(name + '{at}');\n}}\n", at + 1),
    }
}

fn chain(count: usize) -> Vec<SourceUnit> {
    (0..count)
        .map(|at| SourceUnit::new(format!("src/m{at:04}.ts"), AnalysisLanguage::TypeScript, source(at, count)).expect("unit"))
        .collect()
}

fn findings(count: usize) -> Vec<String> {
    let root: PathBuf = std::env::temp_dir().join("ward-synthetic-closure");
    fs::create_dir_all(&root).expect("directory");
    let units = chain(count);
    let toolkit = bundled_toolkit();
    let rules: Vec<_> = toolkit.catalog.iter().filter(|rule| rule.id() == RULE).cloned().collect();
    assert_eq!(rules.len(), 1, "the rule is in the catalog");
    let dependencies = NodeDependencyAdapters::default().for_project(&root, &units);
    let started = Instant::now();
    let result = toolkit.engine.clone().with_dependencies(dependencies).run(&units, &toolkit.frontends, &rules);
    eprintln!("synthetic chain files={count} elapsed_ms={}", started.elapsed().as_millis());
    result
        .findings()
        .iter()
        .map(|f| format!("{}:{}:{}", f.file().unwrap_or_default(), f.line().unwrap_or(0), f.column().unwrap_or(0)))
        .collect()
}

#[test]
fn a_chain_of_files_that_each_reach_all_the_next_reports_the_flow_at_its_call_in_the_first_file() {
    let count = std::env::var("WARD_SYNTHETIC_FILES").ok().and_then(|value| value.parse().ok()).unwrap_or(DEFAULT_FILES);
    assert_eq!(findings(count), ["src/m0000.ts:4:12"], "the request value reaches the file read through {count} files");
}
