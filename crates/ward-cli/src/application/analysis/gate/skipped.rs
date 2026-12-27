//! The files the gate leaves out before analysis, and the reason of each: minified scripts, vendored
//! files, global excludes, files over the size limit and files whose syntax tree is over the work limit.
use super::AnalysisGate;
use crate::application::analysis::{is_script, TooLarge};
use crate::domain::gate::SkippedFile;
use crate::domain::minified;
use crate::domain::oversize;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::port::{AnalysisCache, NodeCount};
use ward_analysis_engine::application::selection::RuleSet;
use ward_analysis_engine::domain::rule::RuleExecutionError;

impl AnalysisGate {
    /// The units without the minified scripts and the vendored files, which are left out before
    /// parsing; a file that `--path` names, or that an agent edited, is analysed all the same.
    pub(super) fn without_skipped(&self, units: Vec<SourceUnit>, set: &RuleSet) -> (Vec<SourceUnit>, Vec<SkippedFile>) {
        let (mut kept, mut skipped) = (Vec::new(), Vec::new());
        for unit in units {
            match self.skip_reason(&unit, set) {
                Some(reason) => skipped.push(SkippedFile::new(unit.path(), reason)),
                None => kept.push(unit),
            }
        }
        for reason in [minified::MINIFIED, minified::VENDORED, minified::EXCLUDED] {
            let files = skipped.iter().filter(|file| file.reason == reason).count();
            if files > 0 {
                log::info!("event=source-skipped reason={reason} files={files}");
            }
        }
        (kept, skipped)
    }

    pub(super) fn skip_reason(&self, unit: &SourceUnit, set: &RuleSet) -> Option<&'static str> {
        if self.named(unit.path()) {
            return None;
        }
        if set.global_excludes().excludes(unit.path()) {
            return Some(minified::EXCLUDED);
        }
        let name = unit.path().rsplit('/').next().unwrap_or_default();
        if is_script(unit.language()) && (minified::minified_name(name) || minified::minified_text(unit.text())) {
            return Some(minified::MINIFIED);
        }
        vendored_reason(unit)
    }

    /// The units without the files over the size limit, which are never analysed: those nobody
    /// named are listed as skipped, and those `--path` names or an agent edited become analysis
    /// errors, so the gate cannot pass a file it did not look at. `too_large` holds the files the
    /// reader did not read; the units over the limit join them.
    pub(super) fn without_oversized(&self, units: Vec<SourceUnit>, mut too_large: Vec<TooLarge>) -> (Vec<SourceUnit>, Vec<SkippedFile>, Vec<RuleExecutionError>) {
        let (large, kept): (Vec<SourceUnit>, Vec<SourceUnit>) = units.into_iter().partition(|unit| unit.text().len() as u64 > oversize::MAX_FILE_BYTES);
        too_large.extend(large.iter().map(|unit| TooLarge { path: unit.path().to_owned(), bytes: unit.text().len() as u64 }));
        too_large.sort_by(|left, right| left.path.cmp(&right.path));
        if !too_large.is_empty() {
            log::info!("event=source-skipped reason={} files={} limit={}", oversize::TOO_LARGE, too_large.len(), oversize::MAX_FILE_BYTES);
        }
        let (named, listed): (Vec<TooLarge>, Vec<TooLarge>) = too_large.into_iter().partition(|file| self.named(&file.path));
        let errors = named.iter().map(|file| RuleExecutionError { rule_id: None, path: Some(file.path.clone()), reason: format!("not analysed: {}", oversize::describe(file.bytes)) }).collect();
        (kept, listed.iter().map(|file| SkippedFile::too_large(&file.path, file.bytes)).collect(), errors)
    }

    /// The units without the files whose syntax tree is over the work limit (#1250), which are not
    /// analysed either: those nobody named are listed as skipped, and those `--path` names or an
    /// agent edited become analysis errors, as for the size limit.
    pub(super) fn without_complex(&self, units: Vec<SourceUnit>, budget: oversize::SyntaxBudget, cache: &dyn AnalysisCache) -> (Vec<SourceUnit>, Vec<SkippedFile>, Vec<RuleExecutionError>) {
        let (mut kept, mut complex) = (Vec::new(), Vec::new());
        for unit in units {
            if self.over_budget(&unit, budget, cache) {
                complex.push(unit.path().to_owned());
            } else {
                kept.push(unit);
            }
        }
        if !complex.is_empty() {
            log::info!("event=source-skipped reason={} files={} limit={}", oversize::TOO_COMPLEX, complex.len(), budget.max_nodes);
        }
        let (named, listed): (Vec<_>, Vec<_>) = complex.into_iter().partition(|path| self.named(path));
        let errors = named.into_iter().map(|path| RuleExecutionError { rule_id: None, path: Some(path), reason: format!("not analysed: {}", oversize::describe_nodes(budget.max_nodes)) }).collect();
        (kept, listed.iter().map(|path| SkippedFile::too_complex(path, budget.max_nodes)).collect(), errors)
    }

    /// Whether the syntax tree of `unit` is over the budget. A file the frontend cannot parse is
    /// left to the analysis, which reports it. The frontend stops building at the limit, so a file
    /// over it is never held whole. The verdict is kept in `cache` under the text of the file: the
    /// node count of a file within the limit, or `>` and the limit it went over, so a warm run
    /// parses nothing here.
    pub(super) fn over_budget(&self, unit: &SourceUnit, budget: oversize::SyntaxBudget, cache: &dyn AnalysisCache) -> bool {
        if (unit.text().len() as u64) < budget.measured_from_bytes {
            return false;
        }
        let key = format!("work-{}", sha256(&format!("{}\u{0}{:?}\u{0}{}", self.toolkit.version, unit.language(), unit.text())));
        if let Some(over) = cache.read(&key).and_then(|text| known_verdict(&text, budget.max_nodes)) {
            return over;
        }
        let Some(support) = self.toolkit.frontends.iter().find(|support| support.language() == unit.language()) else {
            return false;
        };
        let Some(count) = support.count_nodes(unit, budget.max_nodes) else {
            return false;
        };
        log::debug!("event=work-measured language={:?} bytes={} count={count:?}", unit.language(), unit.text().len());
        cache.write(&key, &match count {
            NodeCount::Within(nodes) => nodes.to_string(),
            NodeCount::Over => format!(">{}", budget.max_nodes),
        });
        count == NodeCount::Over
    }

    pub(super) fn named(&self, path: &str) -> bool {
        self.focus.paths().iter().chain(&self.settings.named).any(|named| named == path)
    }
}

/// `VENDORED` for a file under a vendor path or, in a script, one that opens with a library banner.
fn vendored_reason(unit: &SourceUnit) -> Option<&'static str> {
    if minified::vendored_path(unit.path()) {
        return Some(minified::VENDORED);
    }
    if is_script(unit.language()) && minified::vendored_header(unit.text()) {
        log::debug!("event=vendored-skipped by=header path={}", unit.path());
        return Some(minified::VENDORED);
    }
    None
}

/// The verdict a cache entry holds for the limit `max_nodes`: whether the file is over it, or none
/// when the entry does not tell (it went over a lower limit, or it is not an entry).
pub(super) fn known_verdict(entry: &str, max_nodes: u64) -> Option<bool> {
    match entry.strip_prefix('>') {
        Some(went_over) => went_over.parse::<u64>().ok().filter(|limit| max_nodes <= *limit).map(|_| true),
        None => entry.parse::<u64>().ok().map(|nodes| nodes > max_nodes),
    }
}
