//! The tree of every Python file of the Healthchecks and CTFd corpora equals the Java dump.
//!
//! Skipped unless `WARD_CORPUS_PYTHON` is set. The corpora sit in the fixed folder
//! `target/corpus` of the repository: `out` holds the output of
//! `ward-cli/src/test/resources/corpus/fetch-corpora.sh`, and `golden` the dumps that the Java
//! `SpikeTreeDumpTest` wrote for the same sources, one `<corpus folder>/<path>.py.tree` file each:
//!
//! ```text
//! sh ward-cli/src/test/resources/corpus/fetch-corpora.sh <manifest> target/corpus/cache target/corpus/out
//! ./mvnw -pl ward-frontend-antlr -am -Djacoco.skip=true -Dsurefire.failIfNoSpecifiedTests=false \
//!   -Dtest=SpikeTreeDumpTest \
//!   -Dward.spike.dump.in=target/corpus/out/python/healthchecks-5.0.3:target/corpus/out/flask/CTFd-3.8.9 \
//!   -Dward.spike.dump.out=target/corpus/golden test
//! WARD_CORPUS_PYTHON=1 cargo test -p ward-frontend --test python_corpus
//! ```

mod common;

use common::dump;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::python::PythonFrontend;

const CORPORA: [&str; 2] = ["python/healthchecks-5.0.3", "flask/CTFd-3.8.9"];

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
fn every_corpus_file_gives_the_java_tree() {
    if std::env::var_os("WARD_CORPUS_PYTHON").is_none() {
        return;
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/corpus");
    let (corpus, golden) = (base.join("out"), base.join("golden"));
    let (mut files, mut different, mut parse_time) = (0, Vec::new(), std::time::Duration::ZERO);
    for name in CORPORA {
        let root = corpus.join(name);
        let folder = root.file_name().unwrap().to_owned();
        for file in sources(&root) {
            let text = fs::read_to_string(&file).unwrap();
            let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, text).unwrap();
            let start = Instant::now();
            let parsed = PythonFrontend.parse(&unit);
            parse_time += start.elapsed();
            let mut actual = String::new();
            dump(&parsed.tree, 0, &mut actual);
            let relative = file.strip_prefix(&root).unwrap();
            let expected = fs::read_to_string(
                golden
                    .join(&folder)
                    .join(format!("{}.tree", relative.display())),
            )
            .unwrap();
            files += 1;
            if actual != expected {
                different.push(relative.display().to_string());
            }
        }
    }
    eprintln!(
        "python corpus: {files} files, parse and shape {} ms",
        parse_time.as_millis()
    );
    assert!(files > 0, "no Python files under {}", corpus.display());
    assert!(
        different.is_empty(),
        "{} files differ: {:?}",
        different.len(),
        &different[..different.len().min(10)]
    );
}
