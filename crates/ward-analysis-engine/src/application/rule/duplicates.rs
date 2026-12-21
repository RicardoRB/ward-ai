//! The duplicate-code rules, run once over the whole project: a duplicate is a fact about several
//! files. Each language is compared with its own tokens only.

use crate::domain::duplicates::{
    Clone as TokenClone, DuplicateCodeOptions, DuplicatedShare, FileTokens, Interner, detect_files,
    tokens_of,
};
use crate::domain::rule::RuleDefinition;
use super::frontend::FrontendSupport;
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisLanguage, FindingDetail, FlowStep, SourceUnit,
};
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
) -> Vec<AnalysisFinding> {
    rules
        .iter()
        .filter(|rule| is_duplicate_rule(rule))
        .flat_map(|rule| rule_findings(rule, units, frontends, limit))
        .collect()
}

fn rule_findings(
    rule: &RuleDefinition,
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
    limit: &WorkLimit,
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
    let files = tokens_by_file(units, frontend, &options, limit);
    log::debug!("event=duplicate-code rule={} files={}", rule.id(), files.len());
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

fn tokens_by_file(
    units: &[SourceUnit],
    frontend: &FrontendSupport,
    options: &DuplicateCodeOptions,
    limit: &WorkLimit,
) -> BTreeMap<String, FileTokens> {
    let language: AnalysisLanguage = frontend.language();
    let own: Vec<&SourceUnit> = units.iter().filter(|unit| unit.language() == language).collect();
    // Each file's tokens become ids as soon as the file is read, so the strings of the whole project
    // are never held at once.
    let interner = Mutex::new(Interner::default());
    let tokens = limit.map(&own, |unit| {
        let tokens = frontend
            .parse(unit)
            .map_or_else(Vec::new, |parsed| tokens_of(&parsed.tree, language, options));
        interner.lock().unwrap_or_else(PoisonError::into_inner).file(&tokens)
    });
    own.iter()
        .map(|unit| unit.path().to_owned())
        .zip(tokens)
        .collect()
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
