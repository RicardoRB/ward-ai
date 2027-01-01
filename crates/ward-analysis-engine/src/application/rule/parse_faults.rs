//! The panics of the frontends that build indexes of the project. An index that parses a file the
//! frontend panics on goes on without it, so that the other files are still checked, and the file is
//! an error of the run.
//!
//! What the run keeps may lack the file. The files that failed while the indexes were built are part
//! of every project digest ([`FaultedRun::seal`]), so what such a run stores is read only by a run
//! whose index lacks the same files. A panic after that, from an index that parses on demand, on a
//! file that is in no key, stops the run from storing anything. A panic is never remembered: every
//! run parses the file again and reports it again.

use super::trees::unparsed_error;
use crate::domain::rule::RuleExecutionError;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, NodeCount, ParseResult};

/// The file and the text digest of each panic of the guarded frontends, in order; clones share
/// them.
#[derive(Debug, Clone, Default)]
pub struct ParseFaults(Arc<Mutex<Vec<(String, String)>>>);

impl ParseFaults {
    /// `frontend` for an index: a panic is recorded here, and the file reads as one that does not
    /// parse.
    #[must_use]
    pub fn guard(&self, frontend: Arc<dyn LanguageFrontend>) -> Arc<dyn LanguageFrontend> {
        Arc::new(Guarded { frontend, faults: self.clone() })
    }

    /// A run that starts now and keeps in `cache`.
    #[must_use]
    pub fn run(&self, cache: Arc<dyn AnalysisCache>) -> FaultedRun {
        let seen = self.seen();
        let sealed = Arc::new(OnceLock::new());
        let cache = Arc::new(Keeping { cache, seen, sealed: Arc::clone(&sealed), faults: self.clone() });
        FaultedRun { faults: self.clone(), seen, sealed, cache }
    }

    /// How many panics there have been.
    #[must_use]
    pub fn seen(&self) -> usize {
        self.files().len()
    }

    fn since(&self, seen: usize) -> BTreeSet<(String, String)> {
        self.files().iter().skip(seen).cloned().collect()
    }

    fn files(&self) -> MutexGuard<'_, Vec<(String, String)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The panics of one run and the cache it keeps in.
pub struct FaultedRun {
    faults: ParseFaults,
    seen: usize,
    /// The files that the keys of the run hold, once [`Self::seal`] has said which.
    sealed: Arc<OnceLock<BTreeSet<(String, String)>>>,
    cache: Arc<dyn AnalysisCache>,
}

impl FaultedRun {
    /// The cache of the run.
    #[must_use]
    pub fn cache(&self) -> Arc<dyn AnalysisCache> {
        Arc::clone(&self.cache)
    }

    /// The files that failed while the indexes were built, for the project digests; empty when
    /// none did. A panic after this stops the writes of the cache.
    #[must_use]
    pub fn seal(&self) -> String {
        let sealed = self.sealed.get_or_init(|| self.faults.since(self.seen));
        sealed.iter().map(|(path, text)| format!("{};{path}{text}", path.len())).collect()
    }

    /// The errors of the run for the files of its panics, one for each file.
    #[must_use]
    pub fn errors(&self) -> Vec<RuleExecutionError> {
        let files: BTreeSet<String> = self.faults.since(self.seen).into_iter().map(|(path, _)| path).collect();
        files.iter().map(|path| unparsed_error(path)).collect()
    }
}

struct Guarded {
    frontend: Arc<dyn LanguageFrontend>,
    faults: ParseFaults,
}

impl LanguageFrontend for Guarded {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        catch_unwind(AssertUnwindSafe(|| self.frontend.parse(unit))).unwrap_or_else(|_| {
            log::warn!("event=frontend-panic stage=index language={:?}", unit.language());
            self.faults.files().push((unit.path().to_owned(), sha256(unit.text())));
            unread(unit)
        })
    }

    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        self.frontend.count_nodes(unit, max_nodes)
    }
}

/// What an index gets for a file it cannot be given: no tree, and a diagnostic, so that nothing is
/// stored for the file.
fn unread(unit: &SourceUnit) -> ParseResult {
    let detail = FindingDetail { rule_id: "syntax".to_owned(), severity: AnalysisSeverity::Error, message: "the unit could not be parsed".to_owned() };
    let diagnostic = AnalysisFinding::new(detail, Some(unit.path().to_owned()), Some((1, 1)));
    ParseResult { tree: SyntaxNode::leaf("unparsed", Span::NOWHERE), diagnostics: diagnostic.into_iter().collect() }
}

struct Keeping {
    cache: Arc<dyn AnalysisCache>,
    seen: usize,
    sealed: Arc<OnceLock<BTreeSet<(String, String)>>>,
    faults: ParseFaults,
}

impl Keeping {
    /// Whether the keys of the run hold every file it has crashed on; before the seal they are not
    /// made yet.
    fn keyed(&self) -> bool {
        self.sealed.get().is_none_or(|sealed| self.faults.files().iter().skip(self.seen).all(|file| sealed.contains(file)))
    }
}

impl AnalysisCache for Keeping {
    fn read(&self, key: &str) -> Option<String> {
        self.cache.read(key)
    }

    fn write(&self, key: &str, value: &str) {
        if self.keyed() {
            self.cache.write(key, value);
        }
    }

    fn contains(&self, key: &str) -> bool {
        self.cache.contains(key)
    }

    fn finish(&self) {
        self.cache.finish();
    }

    fn finish_after_edit(&self) {
        self.cache.finish_after_edit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::rule::FrontendSupport;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use ward_analysis_api::domain::ir::AnalysisLanguage;
    use ward_analysis_api::domain::port::TypeFacts;
    use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

    /// Crashes on the files whose name starts with `odd`.
    struct Faulty;

    impl LanguageFrontend for Faulty {
        fn parse(&self, unit: &SourceUnit) -> ParseResult {
            if unit.path().starts_with("odd") {
                std::panic::panic_any("injected");
            }
            ParseResult { tree: SyntaxNode::leaf("file", Span::NOWHERE), diagnostics: Vec::new() }
        }
    }

    #[derive(Default)]
    struct Written(Mutex<Vec<String>>);

    impl AnalysisCache for Written {
        fn read(&self, _: &str) -> Option<String> {
            None
        }

        fn write(&self, key: &str, _: &str) {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).push(key.to_owned());
        }

        fn finish_after_edit(&self) {
            self.write("finished after an edit", "");
        }
    }

    fn parse(faults: &ParseFaults, path: &str) -> ParseResult {
        let unit = SourceUnit::new(path, AnalysisLanguage::Python, "x = 1\n").expect("unit");
        faults.guard(Arc::new(Faulty)).parse(&unit)
    }

    fn keys(written: &Written) -> Vec<String> {
        written.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    #[test]
    fn the_end_of_a_check_after_an_edit_reaches_the_cache_as_such() {
        let written = Arc::new(Written::default());
        ParseFaults::default().run(Arc::clone(&written) as Arc<dyn AnalysisCache>).cache().finish_after_edit();
        assert_eq!(keys(&written), ["finished after an edit"]);
    }

    #[test]
    fn a_crash_of_an_index_reads_as_a_file_that_does_not_parse_and_is_one_error_of_the_run() {
        let faults = ParseFaults::default();
        let run = faults.run(Arc::new(Written::default()));
        assert!(!parse(&faults, "odd.py").diagnostics.is_empty());
        assert!(parse(&faults, "good.py").diagnostics.is_empty());
        let _ = parse(&faults, "odd.py");
        assert_eq!(run.errors(), [unparsed_error("odd.py")]);
    }

    #[test]
    fn a_later_run_has_no_error_of_an_earlier_crash() {
        let faults = ParseFaults::default();
        let _ = parse(&faults, "odd.py");
        let run = faults.run(Arc::new(Written::default()));
        assert!(run.errors().is_empty());
        assert_eq!(run.seal(), "");
    }

    #[test]
    fn what_a_run_keeps_after_a_crash_it_knew_at_the_seal_is_written() {
        let faults = ParseFaults::default();
        let written = Arc::new(Written::default());
        let run = faults.run(Arc::clone(&written) as Arc<dyn AnalysisCache>);
        let _ = parse(&faults, "odd.py");
        assert!(run.seal().contains("odd.py"));
        run.cache().write("after", "");
        assert_eq!(keys(&written), ["after"]);
    }

    #[test]
    fn nothing_is_written_after_a_crash_that_no_key_holds() {
        let faults = ParseFaults::default();
        let written = Arc::new(Written::default());
        let run = faults.run(Arc::clone(&written) as Arc<dyn AnalysisCache>);
        run.cache().write("before", "");
        assert_eq!(run.seal(), "");
        let _ = parse(&faults, "odd.py");
        run.cache().write("after", "");
        assert_eq!(keys(&written), ["before"]);
    }

    #[test]
    fn a_later_crash_on_a_file_that_the_keys_hold_keeps_the_run_writing() {
        let faults = ParseFaults::default();
        let written = Arc::new(Written::default());
        let run = faults.run(Arc::clone(&written) as Arc<dyn AnalysisCache>);
        let _ = parse(&faults, "odd.py");
        assert!(run.seal().contains("odd.py"));
        let _ = parse(&faults, "odd.py");
        run.cache().write("after", "");
        let _ = parse(&faults, "odder.py");
        run.cache().write("later", "");
        assert_eq!(keys(&written), ["after"]);
    }

    /// Facts that count how often their digest is asked for.
    #[derive(Default)]
    struct Counted(AtomicUsize);

    impl TypeFacts for Counted {
        fn facts_in(&self, _: &SourceUnit, _: Option<&SyntaxNode>, _: &[Span], _: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
            Arc::default()
        }

        fn project_digest(&self) -> String {
            self.0.fetch_add(1, Ordering::SeqCst);
            "facts".to_owned()
        }
    }

    #[test]
    fn a_healthy_run_takes_each_project_digest_once_and_a_missing_file_changes_it() {
        let facts = Arc::new(Counted::default());
        let support = FrontendSupport::new(AnalysisLanguage::Python, Arc::new(Faulty)).with_type_facts(Arc::clone(&facts) as Arc<dyn TypeFacts>);
        let whole = support.project_digest().to_owned();
        let healthy = support.lacking("");
        assert_eq!(healthy.project_digest(), whole);
        assert_eq!(facts.0.load(Ordering::SeqCst), 1);
        assert_ne!(healthy.lacking("6;odd.py").project_digest(), whole);
    }

    #[test]
    fn the_project_digest_says_which_files_the_indexes_lack() {
        let faults = ParseFaults::default();
        let run = faults.run(Arc::new(Written::default()));
        let support = FrontendSupport::new(AnalysisLanguage::Python, Arc::new(Faulty));
        let whole = support.project_digest().to_owned();
        let _ = parse(&faults, "odd.py");
        let lacking = support.clone().lacking(&run.seal());
        assert_ne!(lacking.project_digest(), whole);
        assert_eq!(support.lacking("").project_digest(), whole);
    }
}
