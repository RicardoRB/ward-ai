//! Writes the scope and control-flow dumps of each Rust file of the syntax, rule and format fixtures into
//! `target/rust-parity-dump/`, under the names a Java run of `ScopeDump` and `ControlFlowDump` writes (the path from the
//! repository root with `/` and `.` as `_`), so the two folders can be compared with `diff -r`.
//! The dumps are written only when `WARD_RUST_DUMP` is set; every run compares the SHA-256 of each
//! dump with `parity-digests.txt`, written from dumps that equal the Java ones, and
//! `WARD_RUST_DUMP=write` rewrites that file after such a comparison. Since 0.14.0 the flow dumps
//! also hold the call site of each macro (`warn!@log`), which the Java dump has no site for,
//! mark the calls whose success value alone is taken (`ward:success-value`, #1370), mark each value
//! returned without `return` (`ward:returned-value`) and hold a `boundValue` node for each value a `match` arm or a
//! `let` of a block, `if` or `match` binds (#1372).
//! They also mark what each half of a returned result comes from (`ward:result-value`, `ward:result-taken`), the
//! error that `?` passes on included, mark the calls whose error value alone is taken (`ward:error-value`), bind the
//! pattern of a result from what its half comes from, and write the values of a loop's `break`s and of `x = match ..`
//! from each of them. A `self` receiver has no parameter access, as a call passes it no argument (#1406).

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::ir::render_control_flow as render;
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend, ScopeAnalysis};
use ward_analysis_api::domain::scope::dump;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::flow::RustControlFlow;
use ward_lang_rust::domain::scopes::RustScopes;
use ward_lang_rust::infrastructure::builtins::RustBuiltins;

const FOLDERS: [&str; 3] = [
    "testdata/frontend-antlr/syntax/rust",
    "testdata/rules/rust",
    "testdata/frontend-antlr/format/rust",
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
fn the_dumps_of_the_fixtures_keep_their_digests() {
    let mode = std::env::var("WARD_RUST_DUMP").ok();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = root.join("target/rust-parity-dump");
    if mode.is_some() {
        fs::create_dir_all(&out).expect("output folder");
    }
    let mut files = Vec::new();
    FOLDERS.iter().for_each(|f| sources(&root.join(f), &mut files));
    files.sort();
    let mut digests = String::new();
    let scopes = RustScopes::new(Arc::new(RustBuiltins));
    for file in files {
        let text = fs::read_to_string(&file).expect("file");
        let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, &text).expect("unit");
        let parsed = RustFrontend.parse(&unit);
        if !parsed.diagnostics.is_empty() {
            continue;
        }
        let relative = file.strip_prefix(&root).expect("inside the repository");
        let name = relative.to_string_lossy().replace(['/', '\\', '.'], "_");
        let scope_dump = dump(&scopes.analyze(&unit, &parsed.tree));
        let graphs: String = RustControlFlow::default()
            .lower(&unit, &parsed.tree)
            .graphs
            .iter()
            .map(|g| format!("{}\n----\n", render(g)))
            .collect();
        let _ = writeln!(digests, "{name} {} {}", sha256(&scope_dump), sha256(&graphs));
        if mode.is_some() {
            fs::write(out.join(format!("{name}.scopes")), scope_dump).expect("write");
            fs::write(out.join(format!("{name}.cfg")), graphs).expect("write");
        }
    }
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/parity-digests.txt");
    if mode.as_deref() == Some("write") {
        fs::write(&committed, &digests).expect("digests written");
    }
    let expected = fs::read_to_string(&committed).expect("digests");
    for (actual, wanted) in digests.lines().zip(expected.lines()) {
        assert_eq!(actual, wanted, "a scope or flow dump changed; compare it with the Java dump");
    }
    assert_eq!(digests.lines().count(), expected.lines().count(), "the fixture files changed");
}
