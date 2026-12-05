//! The rules about removing an operation or a path: removed without being deprecated, removed
//! before its sunset date, removed with a sunset that is not a date. oasdiff reports the last one
//! under one id whether an operation or a whole path went away.
use super::operation_index::{Op, OperationIndex};
use super::{BreakingFinding, BreakingRule, CivilDate, DocumentPair, lifecycle};
use crate::domain::document::DocNode;

const PARSE: &str = "api-path-sunset-parse";

/// Whether an operation or its whole path went away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Operation,
    Path,
}

/// How the removed operation had announced its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    NotDeprecated,
    BeforeSunset,
    SunsetInvalid,
    Ok,
}

impl Verdict {
    fn reason(self) -> &'static str {
        match self {
            Self::NotDeprecated => "without deprecation",
            Self::BeforeSunset => "before its sunset date",
            Self::SunsetInvalid => "while its sunset date is not a date",
            Self::Ok => "",
        }
    }
}

/// The removal rules, one per oasdiff check.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![
        rule("api-removed-without-deprecation", Some(Level::Operation), Verdict::NotDeprecated),
        rule("api-removed-before-sunset", Some(Level::Operation), Verdict::BeforeSunset),
        rule("api-path-removed-without-deprecation", Some(Level::Path), Verdict::NotDeprecated),
        rule("api-path-removed-before-sunset", Some(Level::Path), Verdict::BeforeSunset),
        rule(PARSE, None, Verdict::SunsetInvalid),
    ]
}

fn rule(id: &str, level: Option<Level>, verdict: Verdict) -> BreakingRule {
    BreakingRule::new(id, move |pair| removals(pair, level, verdict))
}

fn removals(pair: &DocumentPair, level: Option<Level>, verdict: Verdict) -> Vec<BreakingFinding> {
    let revision = OperationIndex::new(&pair.revision);
    let mut findings = Vec::new();
    for removed in OperationIndex::new(&pair.base).all() {
        if revision.counterpart(removed).is_some() {
            continue;
        }
        let path = revision.path(&removed.path);
        let actual = if path.is_some() { Level::Operation } else { Level::Path };
        if level.is_none_or(|wanted| wanted == actual) && verdict_of(removed, pair.today) == verdict {
            let root = pair.revision.root();
            let at = path.unwrap_or_else(|| root.get("paths").unwrap_or(root));
            findings.push(finding(removed, actual, verdict, at));
        }
    }
    findings
}

fn finding(removed: &Op, level: Level, verdict: Verdict, at: &DocNode) -> BreakingFinding {
    let what = if level == Level::Path {
        format!("path {}", removed.path)
    } else {
        "operation".to_owned()
    };
    let message = format!("the {what} was removed {}", verdict.reason());
    BreakingFinding::on(id_of(level, verdict), &removed.method, &removed.path, at, &message)
}

fn id_of(level: Level, verdict: Verdict) -> &'static str {
    let path = level == Level::Path;
    match verdict {
        Verdict::SunsetInvalid => PARSE,
        Verdict::BeforeSunset if path => "api-path-removed-before-sunset",
        Verdict::BeforeSunset => "api-removed-before-sunset",
        _ if path => "api-path-removed-without-deprecation",
        _ => "api-removed-without-deprecation",
    }
}

fn verdict_of(removed: &Op, today: CivilDate) -> Verdict {
    if !lifecycle::deprecated(&removed.node) {
        return Verdict::NotDeprecated;
    }
    let Some(sunset) = lifecycle::sunset(&removed.node) else {
        return Verdict::Ok;
    };
    match lifecycle::day(sunset) {
        None => Verdict::SunsetInvalid,
        Some(day) if day > today => Verdict::BeforeSunset,
        Some(_) => Verdict::Ok,
    }
}
