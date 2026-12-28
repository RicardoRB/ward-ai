//! For every file of the pinned Java and Kotlin corpora, the class model that was stored and decoded
//! reads as the one just built. Skipped unless `WARD_CORPUS_JAVA` or `WARD_CORPUS_KOTLIN` is set.
use super::index_tests::Memory;
use super::jdk_for_release;
use crate::domain::types::{JvmLibrary, probe};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, ProjectContext, WorkLimit};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;

fn sources(root: &Path, folder: &Path, units: &mut Vec<SourceUnit>) {
    for path in std::fs::read_dir(folder).expect("folder").map(|entry| entry.expect("entry").path()) {
        if path.is_dir() {
            sources(root, &path, units);
            continue;
        }
        let language = match path.extension().and_then(|extension| extension.to_str()) {
            Some("java") => AnalysisLanguage::Java,
            Some("kt") => AnalysisLanguage::Kotlin,
            _ => continue,
        };
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let name = path.strip_prefix(root).expect("below the root").to_string_lossy().replace('\\', "/");
        units.push(SourceUnit::new(name, language, text).expect("unit"));
    }
}

/// The files of one project that differ between the run that stored the entries and the run that
/// read them, with the number of files and of entries read.
fn differences(units: Vec<SourceUnit>) -> (Vec<String>, usize, usize) {
    let library: Arc<dyn JvmLibrary> = jdk_for_release(None).expect("a JDK to read classes from");
    let java: Arc<dyn LanguageFrontend> = Arc::new(JavaFrontend);
    let kotlin: Arc<dyn LanguageFrontend> = Arc::new(KotlinFrontend);
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    let cache: Arc<dyn AnalysisCache> = Arc::new(Memory::default());
    let context = ProjectContext::new(units, BTreeMap::new(), Arc::clone(&java), Arc::new(WorkLimit::new(threads).expect("threads"))).with_cache(cache);
    let fresh = probe::entries(&context, &library, &java, &kotlin, "corpus");
    let stored = probe::entries(&context, &library, &java, &kotlin, "corpus");
    assert_eq!(fresh.len(), stored.len());
    let cached = stored.values().filter(|file| !file.parsed).count();
    let differing = fresh.iter().filter(|(path, file)| stored.get(*path).is_none_or(|other| other.declares != file.declares)).map(|(path, _)| path.clone()).collect();
    (differing, fresh.len(), cached)
}

fn check(variable: &str, corpus: &str) {
    if std::env::var_os(variable).is_none() {
        return;
    }
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/corpus/out").join(corpus);
    for project in std::fs::read_dir(&out).expect("the fetched corpus").map(|entry| entry.expect("entry").path()) {
        let mut units = Vec::new();
        sources(&out, &project, &mut units);
        let (differing, total, cached) = differences(units);
        eprintln!("{}: {total} files, {cached} entries read, {} differ", project.display(), differing.len());
        assert!(total > 0 && cached > 0);
        assert_eq!(differing, Vec::<String>::new());
    }
}

#[test]
fn every_stored_java_class_model_reads_as_a_fresh_one() {
    check("WARD_CORPUS_JAVA", "java");
}

#[test]
fn every_stored_kotlin_class_model_reads_as_a_fresh_one() {
    check("WARD_CORPUS_KOTLIN", "kotlin");
}
