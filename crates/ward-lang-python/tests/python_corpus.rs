//! The scope and control-flow dump of every Python file of the Healthchecks and CTFd corpora and of the syntax
//! fixtures equals the dump of the Java `PythonAnalysisDumpTest`.
//! The control-flow dump takes the absolute path of the file as the path of the unit, as Java did.
//!
//! Skipped unless `WARD_CORPUS_PYTHON` is set. The sources sit in the fixed folder
//! `target/corpus/out` of the repository (see `ward-frontend/tests/python_corpus.rs`), and
//! `target/corpus/dump` holds the Java dumps:
//!
//! ```text
//! ./mvnw -pl ward-lang-python -am -Djacoco.skip=true -Dsurefire.failIfNoSpecifiedTests=false \
//!   -Dtest=PythonAnalysisDumpTest \
//!   -Dward.python.dump.in=target/corpus/out/python/healthchecks-5.0.3:target/corpus/out/flask/CTFd-3.8.9:ward-frontend-antlr/src/test/resources/syntax/python \
//!   -Dward.python.dump.out=target/corpus/dump test
//! WARD_CORPUS_PYTHON=1 cargo test -p ward-lang-python --test python_corpus
//! ```

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, render_control_flow};
use ward_analysis_api::domain::port::{
    BuiltinNames, ControlFlowLowering, LanguageFrontend, ScopeAnalysis,
};
use ward_analysis_api::domain::scope::dump;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::domain::flow::PythonControlFlow;
use ward_lang_python::domain::scopes::PythonScopes;

const FOLDERS: [&str; 3] = [
    "python/healthchecks-5.0.3",
    "flask/CTFd-3.8.9",
    "python/syntax",
];

fn sources(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "py") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_file_gives_the_java_scopes() {
    if std::env::var_os("WARD_CORPUS_PYTHON").is_none() {
        return;
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/corpus");
    let syntax =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../ward-frontend/tests/fixtures/python");
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let analysis = PythonScopes::new(none);
    let (mut files, mut different, mut elapsed) = (0, Vec::new(), std::time::Duration::ZERO);
    for name in FOLDERS {
        let root = if name.ends_with("syntax") {
            syntax.clone()
        } else {
            base.join("out").join(name)
        };
        let folder = root.file_name().unwrap().to_owned();
        let folder = if name.ends_with("syntax") {
            "python".into()
        } else {
            folder
        };
        for file in sources(&root) {
            let text = fs::read_to_string(&file).unwrap();
            let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, text).unwrap();
            let tree = PythonFrontend.parse(&unit).tree;
            let start = Instant::now();
            let actual = dump(&analysis.analyze(&unit, &tree));
            elapsed += start.elapsed();
            let relative = file.strip_prefix(&root).unwrap();
            let golden = base
                .join("dump")
                .join(&folder)
                .join(format!("{}.scopes", relative.display()));
            files += 1;
            if actual != fs::read_to_string(golden).unwrap() {
                different.push(relative.display().to_string());
            }
        }
    }
    eprintln!("python scopes: {files} files, {} ms", elapsed.as_millis());
    assert!(files > 0);
    assert!(
        different.is_empty(),
        "{} files differ: {:?}",
        different.len(),
        &different[..different.len().min(10)]
    );
}

#[test]
fn every_file_gives_the_java_control_flow() {
    if std::env::var_os("WARD_CORPUS_PYTHON").is_none() {
        return;
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/corpus");
    let syntax =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../ward-frontend/tests/fixtures/python");
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let _ = none;
    let (mut files, mut different, mut elapsed) = (0, Vec::new(), std::time::Duration::ZERO);
    for name in FOLDERS {
        let root = if name.ends_with("syntax") {
            syntax.clone()
        } else {
            base.join("out").join(name)
        };
        let folder = root.file_name().unwrap().to_owned();
        let folder = if name.ends_with("syntax") {
            "python".into()
        } else {
            folder
        };
        for file in sources(&root) {
            let text = fs::read_to_string(&file).unwrap();
            let path = file.canonicalize().unwrap();
            let unit =
                SourceUnit::new(path.to_string_lossy(), AnalysisLanguage::Python, text).unwrap();
            let tree = PythonFrontend.parse(&unit).tree;
            let start = Instant::now();
            let actual: String = PythonControlFlow
                .lower(&unit, &tree)
                .graphs
                .iter()
                .map(render_control_flow)
                .collect();
            elapsed += start.elapsed();
            let relative = file.strip_prefix(&root).unwrap();
            let golden = base
                .join("dump")
                .join(&folder)
                .join(format!("{}.cfg", relative.display()));
            files += 1;
            if actual != fs::read_to_string(golden).unwrap() {
                different.push(relative.display().to_string());
            }
        }
    }
    eprintln!(
        "python control flow: {files} files, {} ms",
        elapsed.as_millis()
    );
    assert!(files > 0);
    assert!(
        different.is_empty(),
        "{} files differ: {:?}",
        different.len(),
        &different[..different.len().min(10)]
    );
}
