//! The duplicate-code rules, run once over the whole project: a duplicate is a fact about several
//! files. Each language is compared with its own tokens only. With a cache, the tokens of each file
//! are kept, so a run parses only the files that changed (see [`entry`]).

mod entry;

use super::file_entry::Store;
use crate::domain::duplicates::{
    Clone as TokenClone, DuplicateCodeOptions, DuplicatedShare, FileTokens, Interner, detect_files,
    tokens_of,
};
use crate::domain::rule::RuleDefinition;
use super::frontend::FrontendSupport;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use ward_analysis_api::domain::ir::{AnalysisFinding, FindingDetail, FlowStep, SourceUnit};
use ward_analysis_api::domain::port::WorkLimit;

const SUFFIX: &str = "/duplicate-code";

/// Whether `rule` is a duplicate-code rule of one language.
#[must_use]
pub fn is_duplicate_rule(rule: &RuleDefinition) -> bool {
    rule.id().ends_with(SUFFIX)
}

/// The findings of every duplicate-code rule among `rules`, over the units of its language.
pub(super) fn run(
    rules: &[RuleDefinition],
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
    limit: &WorkLimit,
    store: Option<Store>,
) -> Vec<AnalysisFinding> {
    rules
        .iter()
        .filter(|rule| is_duplicate_rule(rule))
        .flat_map(|rule| rule_findings(rule, units, frontends, limit, store))
        .collect()
}

fn rule_findings(
    rule: &RuleDefinition,
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
    limit: &WorkLimit,
    store: Option<Store>,
) -> Vec<AnalysisFinding> {
    let Some(language) = rule.languages().iter().next().copied() else {
        return Vec::new();
    };
    let Some(frontend) = frontends.iter().find(|support| support.language() == language) else {
        return Vec::new();
    };
    let Ok(options) = DuplicateCodeOptions::parse(rule.body()) else {
        log::warn!("event=duplicate-code-options rule={}", rule.id());
        return Vec::new();
    };
    let reader = Reader { frontend, options, store, interner: Mutex::default() };
    let (files, parsed) = reader.tokens_by_file(units, limit);
    log::debug!("event=duplicate-code rule={} files={} parsed={parsed} cached={}", rule.id(), files.len(), files.len() - parsed);
    let clones = detect_files(&files, options.min_tokens);
    let mut findings: Vec<AnalysisFinding> =
        clones.iter().filter_map(|clone| finding(rule, clone)).collect();
    let share = DuplicatedShare::of_files(&files, &clones);
    if share.exceeds(options.max_duplicated_percent) {
        findings.extend(
            clones
                .first()
                .and_then(|first| share_finding(rule, &options, &share, first)),
        );
    }
    findings
}

/// What reads the tokens of the files of one language for one rule.
struct Reader<'a> {
    frontend: &'a FrontendSupport,
    options: DuplicateCodeOptions,
    store: Option<Store<'a>>,
    /// Each file's tokens become ids as soon as the file is read, so the strings of the whole
    /// project are never held at once.
    interner: Mutex<Interner>,
}

impl Reader<'_> {
    /// The tokens of each unit of the language by path, and how many files were parsed for them.
    fn tokens_by_file(&self, units: &[SourceUnit], limit: &WorkLimit) -> (BTreeMap<String, FileTokens>, usize) {
        let language = self.frontend.language();
        let own: Vec<&SourceUnit> = units.iter().filter(|unit| unit.language() == language).collect();
        let read = limit.map(&own, |unit| self.tokens(unit));
        let parsed = read.iter().filter(|(_, parsed)| *parsed).count();
        let files = own.iter().map(|unit| unit.path().to_owned()).zip(read.into_iter().map(|(tokens, _)| tokens)).collect();
        (files, parsed)
    }

    /// The tokens of `unit` and whether it was parsed for them: those of its entry, else those of
    /// its tree, which are stored. A file that the frontend gives no result for has no token and no
    /// entry, so every run parses it again.
    fn tokens(&self, unit: &SourceUnit) -> (FileTokens, bool) {
        let entry = self.store.map(|store| (store.cache, entry::key(store.release, unit, &self.options)));
        let stored = entry.as_ref().and_then(|(cache, key)| cache.read(key));
        if let Some(found) = stored.as_deref().and_then(entry::decode).and_then(|found| self.interner().table(&found.values, &found.tokens)) {
            return (found, false);
        }
        let Some(parsed) = self.frontend.parse(unit) else { return (FileTokens::default(), true) };
        let tokens = tokens_of(&parsed.tree, self.frontend.language(), &self.options);
        if let Some((cache, key)) = &entry {
            cache.write(key, &entry::encode(&tokens));
        }
        (self.interner().file(&tokens), true)
    }

    fn interner(&self) -> MutexGuard<'_, Interner> {
        self.interner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The project-level finding, placed at the start of the file of the first clone.
fn share_finding(
    rule: &RuleDefinition,
    options: &DuplicateCodeOptions,
    share: &DuplicatedShare,
    first: &TokenClone,
) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: rule.id().to_owned(),
        severity: rule.severity(),
        message: format!(
            "duplicated code covers {}% of the tokens ({} of {}), above the maximum of {}%",
            share.percent(),
            share.duplicated_tokens(),
            share.total_tokens(),
            options.max_duplicated_percent
        ),
    };
    AnalysisFinding::new(detail, Some(first.copies[0].path.clone()), Some((1, 1))).ok()
}

fn finding(rule: &RuleDefinition, clone: &TokenClone) -> Option<AnalysisFinding> {
    let copies = &clone.copies;
    let steps = copies
        .iter()
        .enumerate()
        .map(|(index, copy)| FlowStep {
            span: copy.span,
            message: format!(
                "copy {} of {} of the duplicated code",
                index + 1,
                copies.len()
            ),
            file: Some(copy.path.clone()),
        })
        .collect();
    let first = &copies[0];
    let detail = FindingDetail {
        rule_id: rule.id().to_owned(),
        severity: rule.severity(),
        message: format!(
            "duplicated code of {} tokens, also found at {} other place(s)",
            clone.length,
            copies.len() - 1
        ),
    };
    let position = (first.span.start_line(), first.span.start_column());
    AnalysisFinding::new(detail, Some(first.path.clone()), Some(position))
        .ok()
        .map(|found| found.with_flow(steps, None, Vec::new()))
}
