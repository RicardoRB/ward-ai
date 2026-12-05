//! The rules about the sunset date of an operation, a parameter or a property that exists in both
//! documents. The minimum deprecation period is zero days, as in oasdiff without its deprecation
//! flags, so a sunset is too small only when it is already past.
use super::subjects::{self, Subject};
use super::{BreakingFinding, BreakingRule, CivilDate, DocumentPair, lifecycle};
use crate::domain::document::DocNode;

type Subjects = fn(&DocumentPair) -> Vec<Subject>;

/// The names of the five checks of a family and where to find what they apply to.
struct Family {
    parse: &'static str,
    too_small: &'static str,
    earlier: &'static str,
    changed_too_small: &'static str,
    deleted: &'static str,
    subjects: Subjects,
}

const FAMILIES: [Family; 4] = [
    Family {
        parse: "api-deprecated-sunset-parse",
        too_small: "api-sunset-date-too-small",
        earlier: "api-sunset-date-changed-earlier",
        changed_too_small: "api-sunset-date-changed-too-small",
        deleted: "sunset-deleted",
        subjects: subjects::operations,
    },
    Family {
        parse: "request-parameter-sunset-parse",
        too_small: "request-parameter-sunset-date-too-small",
        earlier: "request-parameter-sunset-date-changed-earlier",
        changed_too_small: "request-parameter-sunset-date-changed-too-small",
        deleted: "request-parameter-sunset-deleted",
        subjects: subjects::parameters,
    },
    Family {
        parse: "request-property-deprecated-sunset-invalid",
        too_small: "request-property-sunset-date-too-small",
        earlier: "request-property-sunset-date-changed-earlier",
        changed_too_small: "request-property-sunset-date-changed-too-small",
        deleted: "request-property-sunset-deleted",
        subjects: subjects::request_properties,
    },
    Family {
        parse: "response-property-deprecated-sunset-invalid",
        too_small: "response-property-sunset-date-too-small",
        earlier: "response-property-sunset-date-changed-earlier",
        changed_too_small: "response-property-sunset-date-changed-too-small",
        deleted: "response-property-sunset-deleted",
        subjects: subjects::response_properties,
    },
];

impl Family {
    fn rules(&self) -> Vec<BreakingRule> {
        vec![
            each(self.parse, self.subjects, unparsable),
            each(self.too_small, self.subjects, too_small),
            each(self.earlier, self.subjects, |change| moved(change, false)),
            each(self.changed_too_small, self.subjects, |change| moved(change, true)),
            each(self.deleted, self.subjects, deleted),
        ]
    }
}

/// The sunset rules, one per oasdiff check that fires with the default flags.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    FAMILIES.iter().flat_map(Family::rules).collect()
}

/// One subject in both documents, the day, and the id a finding gets.
struct Change<'a> {
    subject: &'a Subject,
    today: CivilDate,
    id: &'a str,
}

impl Change<'_> {
    fn sunset(&self) -> Option<&DocNode> {
        lifecycle::sunset(&self.subject.revision)
    }

    fn at(&self, node: &DocNode, message: &str) -> BreakingFinding {
        self.subject.finding(self.id, node, message)
    }
}

fn each(
    id: &'static str,
    subjects: Subjects,
    check: impl Fn(&Change) -> Option<BreakingFinding> + Send + Sync + 'static,
) -> BreakingRule {
    BreakingRule::new(id, move |pair| {
        subjects(pair)
            .iter()
            .filter_map(|subject| {
                check(&Change {
                    subject,
                    today: pair.today,
                    id,
                })
            })
            .collect()
    })
}

fn unparsable(change: &Change) -> Option<BreakingFinding> {
    let now = change.sunset()?;
    let before = lifecycle::sunset(&change.subject.base).map_or("", |node| node.text.as_str());
    if lifecycle::deprecated(&change.subject.revision)
        && before != now.text
        && lifecycle::day(now).is_none()
    {
        return Some(change.at(now, &format!("the sunset date '{}' is not a date", now.text)));
    }
    None
}

fn too_small(change: &Change) -> Option<BreakingFinding> {
    let now = change.sunset()?;
    let past = lifecycle::day(now).is_some_and(|day| day < change.today);
    if lifecycle::deprecated(&change.subject.revision)
        && lifecycle::sunset_day(&change.subject.base).is_none()
        && past
    {
        return Some(change.at(now, "the sunset date is already past"));
    }
    None
}

/// A sunset moved earlier: too small when the new date is past, else just earlier.
fn moved(change: &Change, past_wanted: bool) -> Option<BreakingFinding> {
    let before = lifecycle::sunset_day(&change.subject.base)?;
    let after = lifecycle::sunset_day(&change.subject.revision)?;
    if after < before && (after < change.today) == past_wanted {
        let at = change.sunset()?;
        return Some(change.at(at, &format!("the sunset date moved from {before} to {after}")));
    }
    None
}

fn deleted(change: &Change) -> Option<BreakingFinding> {
    if lifecycle::sunset(&change.subject.base).is_some()
        && change.sunset().is_none()
        && lifecycle::deprecated(&change.subject.revision)
    {
        let message = format!(
            "the sunset date was deleted but the {} stays deprecated",
            change.subject.what
        );
        return Some(change.at(&change.subject.revision, &message));
    }
    None
}
