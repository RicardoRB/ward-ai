//! One entry of a taint specification and the sites it matches.

use super::own_calls;
use crate::domain::regex::JavaRegex;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, ERROR_VALUE, SUCCESS_VALUE};

const ANY_PREFIX: &str = "*";
const UNQUALIFIED: &str = "<none>";
/// A qualifier that starts with this matches only a site whose whole qualifier is the rest, so
/// `=this` is `this.f` and not `this.other.f`.
const EXACT: &str = "=";
/// The except-call marker of a sink that is safe in a text response.
const TEXT_RESPONSE: &str = "<text-response>";
const STRUCTURED_BODY: &str = "<structured-body>";
const PLAIN_RESPONSE: &str = "<plain-response>";
const ROOTED_PATH: &str = "<rooted-path>";
const FIXED_PATH: &str = "<fixed-path>";

/// Which halves of a result, its success value and its error value, hold taint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Halves {
    Both,
    ErrorOnly,
    SuccessOnly,
    Neither,
}

/// A source, sink, sanitizer or propagator.
#[derive(Debug, Clone)]
pub struct TaintEntry {
    /// The kind of site the entry matches.
    pub kind: FlowSiteKind,
    /// The name of the site; a trailing `*` matches a prefix of a member read or of a member write.
    pub name: String,
    /// The type of the receiver.
    pub receiver: Option<String>,
    /// The text of the receiver chain; a leading `*` matches a suffix and a leading `=` the whole.
    pub qualifier: Option<String>,
    /// The guarded argument positions of a sink; the inputs of a propagator.
    pub arguments: Vec<usize>,
    /// The pattern of a string or literal entry.
    pub pattern: Option<JavaRegex>,
    /// The calls inside an argument that make it safe.
    pub except_calls: Vec<String>,
    /// The only calls inside an argument that keep it text.
    pub text_calls: Vec<String>,
    /// Why a source is not proven.
    pub assumptions: Vec<String>,
    /// Which half of a result a source gives taint to.
    pub halves: Halves,
    /// Whether a sink runs its value as code, which escaping for markup does not stop.
    pub runs_code: bool,
    /// Whether a sanitizer makes a value safe to put in markup only, not to run.
    pub markup_only: bool,
}

impl TaintEntry {
    /// Hashes every field; a new one does not compile until it is hashed.
    pub(super) fn hash_fields(&self, state: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        let Self { kind, name, receiver, qualifier, arguments, pattern, except_calls, text_calls, assumptions, halves, runs_code, markup_only } = self;
        (kind, name, receiver, qualifier, arguments, pattern.as_ref().map(JavaRegex::pattern)).hash(state);
        (except_calls, text_calls, assumptions, halves, runs_code, markup_only).hash(state);
    }
}

// Building an entry and its exemptions.
impl TaintEntry {
    /// An entry of `kind` named `name`, with no other conditions.
    #[must_use]
    pub fn new(
        kind: FlowSiteKind,
        name: impl Into<String>,
        receiver: Option<String>,
        qualifier: Option<String>,
        arguments: Vec<usize>,
    ) -> Self {
        Self {
            kind,
            name: name.into(),
            receiver,
            qualifier,
            arguments,
            pattern: None,
            except_calls: Vec::new(),
            text_calls: Vec::new(),
            assumptions: Vec::new(),
            halves: Halves::Both,
            runs_code: false,
            markup_only: false,
        }
    }

    /// The same entry with `assumed` as its assumptions.
    #[must_use]
    pub fn assuming(mut self, assumed: Vec<String>) -> Self {
        self.assumptions = assumed;
        self
    }

    /// The same source entry, giving taint only to `halves` of a result.
    #[must_use]
    pub(super) fn of_halves(mut self, halves: Halves) -> Self {
        self.halves = halves;
        self
    }

    /// Whether a text response makes the sink safe.
    pub(super) fn safe_in_text_response(&self) -> bool {
        self.except_calls.iter().any(|call| call == TEXT_RESPONSE)
    }

    /// Whether a response typed text/plain makes the sink safe, with no `nosniff` header needed.
    pub(super) fn safe_in_plain_response(&self) -> bool {
        self.except_calls.iter().any(|call| call == PLAIN_RESPONSE)
    }

    /// Whether an object or array literal makes the sink safe: the response serialises it as JSON.
    pub(super) fn safe_when_structured(&self) -> bool {
        self.except_calls.iter().any(|call| call == STRUCTURED_BODY)
    }

    /// Whether a `root` option in another argument makes the sink safe: the file is looked up
    /// inside that directory and a path that climbs out of it is refused.
    pub(super) fn safe_when_rooted(&self) -> bool {
        self.except_calls.iter().any(|call| call == ROOTED_PATH)
    }

    /// Whether a value that begins with a fixed path (`'/user/' + id`) makes the sink safe: only
    /// the path on this site can change, not the host.
    pub(super) fn safe_when_fixed_path(&self) -> bool {
        self.except_calls.iter().any(|call| call == FIXED_PATH)
    }

    /// Whether the call at `site` is one of the calls that make an argument safe.
    pub(super) fn exempts(&self, site: &FlowSite) -> bool {
        let call = if site.qualifier.is_empty() {
            site.name.to_string()
        } else {
            format!("{}.{}", site.qualifier, site.name)
        };
        site.kind == FlowSiteKind::Call && self.except_calls.contains(&call)
    }
}

// Matching an entry against a call.
impl TaintEntry {
    /// Whether the entry matches `site`.
    #[must_use]
    pub fn matches(&self, site: &FlowSite) -> bool {
        if site.kind != self.kind || self.takes_other_half(site) {
            return false;
        }
        match self.kind {
            FlowSiteKind::StringBuild => self.pattern_found(&site.name, false),
            FlowSiteKind::Literal => self.pattern_found(&site.name, true),
            FlowSiteKind::Parameter => site.annotations.iter().any(|annotation| *annotation == self.name),
            _ => self.name_matches(site) && self.receiver_matches(site),
        }
    }

    /// Whether `site` takes only the half of a result that this source gives nothing to.
    fn takes_other_half(&self, site: &FlowSite) -> bool {
        let others: &[&str] = match self.halves {
            Halves::Both => return false,
            Halves::ErrorOnly => &[SUCCESS_VALUE],
            Halves::SuccessOnly => &[ERROR_VALUE],
            Halves::Neither => &[SUCCESS_VALUE, ERROR_VALUE],
        };
        site.annotations.iter().any(|a| others.contains(&a.as_str()))
    }

    /// Whether the entry matches only sites of its kind with its name.
    pub(super) fn matches_by_name(&self) -> bool {
        !matches!(self.kind, FlowSiteKind::StringBuild | FlowSiteKind::Literal | FlowSiteKind::Parameter)
            && !self.name.ends_with(ANY_PREFIX)
    }

    /// Whether some site named in `index` may match the entry, judged by kind and name alone; an
    /// entry that never fails this test for a site that it matches, so a false answer proves that
    /// the entry matches no site of the file.
    pub(super) fn may_occur_in(&self, index: &dyn super::shared::SiteNames) -> bool {
        match self.kind {
            FlowSiteKind::StringBuild | FlowSiteKind::Literal => true,
            FlowSiteKind::Parameter => index.has_annotation(&self.name),
            kind => index.has_name(kind, &self.name, self.name.strip_suffix(ANY_PREFIX)),
        }
    }

    fn pattern_found(&self, text: &str, fallback: bool) -> bool {
        self.pattern
            .as_ref()
            .map_or(fallback, |pattern| pattern.is_match(text))
    }

    fn name_matches(&self, site: &FlowSite) -> bool {
        let Some(prefix) = self.name.strip_suffix(ANY_PREFIX) else {
            return self.name == site.name;
        };
        // A prefix names the members read, and any member written: a write has its value as argument.
        (site.arguments.is_empty() || site.kind == FlowSiteKind::MemberWrite)
            && site.name.starts_with(prefix)
            && site.name.len() > prefix.len()
    }

    fn receiver_matches(&self, site: &FlowSite) -> bool {
        if let Some(receiver) = &self.receiver {
            return match &site.receiver_type {
                Some(found) => found == receiver,
                None => self
                    .qualifier
                    .as_ref()
                    .is_some_and(|qualifier| qualifier_matches(qualifier, site)),
            };
        }
        // a call of the project's own method is never what an entry by name alone means
        self.qualifier
            .as_ref()
            .map_or_else(|| !own_calls::is_own(site), |text| qualifier_matches(text, site))
    }
}

fn qualifier_matches(expected: &str, site: &FlowSite) -> bool {
    if expected == UNQUALIFIED {
        return site.qualifier.is_empty();
    }
    if let Some(whole) = expected.strip_prefix(EXACT) {
        return site.qualifier == whole;
    }
    match expected.strip_prefix(ANY_PREFIX) {
        Some(suffix) => site.qualifier.ends_with(suffix),
        None => expected == site.qualifier || in_chain(expected, &site.qualifier),
    }
}

/// Whether `expected` is one member of the `.`-separated `chain`; a `?` before a dot (optional
/// chaining) is not part of the member.
fn in_chain(expected: &str, chain: &str) -> bool {
    let members: Vec<&str> = chain.split('.').collect();
    members.iter().enumerate().any(|(index, member)| {
        let last = index + 1 == members.len();
        let name = if last { member } else { member.strip_suffix('?').unwrap_or(member) };
        name == expected
    })
}
