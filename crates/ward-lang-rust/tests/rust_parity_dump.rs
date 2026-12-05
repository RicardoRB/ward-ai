//! Writes the scope and control-flow dumps of each Rust file of the syntax, rule and format fixtures into
//! `target/rust-parity-dump/`, under the names a Java run of `ScopeDump` and `ControlFlowDump` writes (the path from the
//! repository root with `/` and `.` as `_`), so the two folders can be compared with `diff -r`.
//! Skipped unless `WARD_RUST_DUMP` is set.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::ir::render_control_flow as render;
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend, ScopeAnalysis};
use ward_analysis_api::domain::scope::dump;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::flow::RustControlFlow;
use ward_lang_rust::domain::scopes::RustScopes;
use ward_lang_rust::infrastructure::builtins::RustBuiltins;

const FOLDERS: [&str; 3] = [
    "ward-frontend-antlr/src/test/resources/syntax/rust",
    "ward-cli/src/test/resources/rules/rust",
    "ward-frontend-antlr/src/test/resources/format/rust",
];

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn writes_the_dumps_of_the_fixtures() {
    if std::env::var_os("WARD_RUST_DUMP").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = root.join("target/rust-parity-dump");
    fs::create_dir_all(&out).expect("output folder");
    let mut files = Vec::new();
    FOLDERS.iter().for_each(|f| sources(&root.join(f), &mut files));
    let scopes = RustScopes::new(Arc::new(RustBuiltins));
    for file in files {
        let text = fs::read_to_string(&file).expect("file");
        let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, &text).expect("unit");
        let parsed = RustFrontend.parse(&unit);
        if !parsed.diagnostics.is_empty() {
            continue;
        }
        let relative = file.strip_prefix(&root).expect("inside the repository");
        let name = relative.to_string_lossy().replace(['/', '.'], "_");
        let unit_scopes = scopes.analyze(&unit, &parsed.tree);
        fs::write(out.join(format!("{name}.scopes")), dump(&unit_scopes)).expect("write");
        let graphs: String = RustControlFlow::default()
            .lower(&unit, &parsed.tree)
            .graphs
            .iter()
            .map(|g| format!("{}\n----\n", render(g)))
            .collect();
        fs::write(out.join(format!("{name}.cfg")), graphs).expect("write");
    }
}
