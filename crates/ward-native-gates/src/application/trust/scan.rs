//! The scan: gather the packages of every project, ask their registries, judge each package.

use super::registries::{self, Answers};
use crate::application::vulnerability::ScanTarget;
use crate::domain::dependency::{Dependency, DependencySource, Ecosystem, InventoryError, PackageId};
use crate::domain::trust::{declaration, ManifestTexts, PackageRegistries};
use crate::domain::vulnerability::instant::Instant;
use crate::domain::vulnerability::store::Clock;
use std::collections::{BTreeMap, BTreeSet};

const UNKNOWN_PACKAGE: &str = "ward:deps/unknown-package";
const MINIMUM_RELEASE_AGE: &str = "ward:deps/minimum-release-age";
const NOT_FROM_REGISTRY: &str = "it is not from a registry (a Git, URL, path or snapshot source)";
const NO_DATE: &str = "the registry gives no publication date for this version";
const UNKNOWN_TRANSITIVE: &str = "it is a transitive package not known to the registry";
const NANOS_PER_MILLI: i128 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustOptions {
    pub offline: bool,
    /// How many days old a resolved version must be; 0 turns the age rule off.
    pub minimum_age_days: u32,
    /// Names no public registry holds: an exact name, or a prefix that ends in `*`.
    pub internal: Vec<String>,
}

impl TrustOptions {
    fn is_internal(&self, name: &str) -> bool {
        self.internal.iter().any(|entry| entry.strip_suffix('*').map_or(name == entry, |prefix| name.starts_with(prefix)))
    }
}

pub struct TrustScan<'a> {
    pub inventory: &'a dyn DependencySource,
    pub registries: &'a dyn PackageRegistries,
    pub manifests: &'a dyn ManifestTexts,
    pub clock: &'a dyn Clock,
}

/// A package that failed a rule.
pub(super) struct Untrusted {
    pub file: String,
    pub line: Option<u32>,
    pub package: PackageId,
    pub rule: &'static str,
    pub message: String,
}

/// A package or project that was not checked, which never counts as trusted.
pub(super) struct NotChecked {
    pub subject: String,
    pub reason: String,
}

#[derive(Default)]
pub(super) struct TrustResult {
    pub untrusted: Vec<Untrusted>,
    /// The distinct packages checked against the registry of each ecosystem.
    pub checked: BTreeMap<Ecosystem, usize>,
    pub not_checked: Vec<NotChecked>,
}

pub(super) enum Outcome {
    Checked(TrustResult),
    /// Why nothing could be verified; it names no package.
    Unverified(String),
}

/// The packages to ask about, by the index of the target that holds them.
type Candidates = BTreeMap<(usize, PackageId), Dependency>;

fn describe(id: &PackageId) -> String {
    format!("{} {} {}", id.ecosystem.osv_name(), id.name, id.version)
}

impl TrustScan<'_> {
    /// The first target is the root project, whose dependencies must be readable; a nested project
    /// that is not is listed as not checked.
    pub(super) fn scan(&self, targets: &[ScanTarget], options: &TrustOptions) -> Result<Outcome, InventoryError> {
        if options.offline {
            return Ok(Outcome::Unverified("offline: no registry was asked".to_owned()));
        }
        let start = self.clock.now();
        let mut result = TrustResult::default();
        let candidates = self.candidates(targets, options, &mut result.not_checked)?;
        let answers = match registries::ask(self.registries, candidates.keys().map(|(_, id)| id), options.minimum_age_days > 0) {
            Ok(answers) => answers,
            Err(error) => {
                log::info!("event=dependency-trust outcome=unverified reason={}", error.0);
                return Ok(Outcome::Unverified(format!("could not reach a registry: {}", error.0)));
            }
        };
        self.judge(targets, &candidates, &answers, options, &mut result);
        let millis = self.clock.now().nanos_since(start) / NANOS_PER_MILLI;
        log::info!("event=dependency-trust packages={} findings={} notChecked={} millis={millis}", result.checked.values().sum::<usize>(), result.untrusted.len(), result.not_checked.len());
        Ok(Outcome::Checked(result))
    }

    fn candidates(&self, targets: &[ScanTarget], options: &TrustOptions, not_checked: &mut Vec<NotChecked>) -> Result<Candidates, InventoryError> {
        let mut candidates = Candidates::new();
        let mut skipped: BTreeMap<PackageId, &'static str> = BTreeMap::new();
        for (index, target) in targets.iter().enumerate() {
            let inventory = match self.inventory.read(&target.project) {
                Ok(inventory) => inventory,
                Err(error) if index == 0 => return Err(error),
                Err(error) => {
                    log::warn!("event=dependency-trust nested=unresolved path={} reason={}", target.prefix, error.reason);
                    let reason = format!("its dependencies could not be read: {}: {}. Fix: {}", error.subject, error.reason, error.fix);
                    not_checked.push(NotChecked { subject: format!("project {}", target.prefix), reason });
                    continue;
                }
            };
            for dependency in inventory.modules.into_iter().flat_map(|module| module.dependencies) {
                let id = &dependency.id;
                if options.is_internal(&id.name) {
                    continue;
                }
                if let Some(reason) = self.skip_reason(&dependency) {
                    skipped.entry(id.clone()).or_insert(reason);
                    continue;
                }
                let key = (index, id.clone());
                // A package one module declares and another only reaches counts as declared.
                if candidates.get(&key).is_none_or(|known| dependency.direct() && !known.direct()) {
                    candidates.insert(key, dependency);
                }
            }
        }
        not_checked.extend(skipped.iter().map(|(id, reason)| NotChecked { subject: describe(id), reason: (*reason).to_owned() }));
        Ok(candidates)
    }

    fn skip_reason(&self, dependency: &Dependency) -> Option<&'static str> {
        if dependency.released { self.registries.unsupported(dependency.id.ecosystem, &dependency.id.name) } else { Some(NOT_FROM_REGISTRY) }
    }

    fn judge(&self, targets: &[ScanTarget], candidates: &Candidates, answers: &Answers, options: &TrustOptions, result: &mut TrustResult) {
        let limit = self.clock.now().plus_days(-i64::from(options.minimum_age_days));
        let mut unverified: BTreeMap<&PackageId, &str> = BTreeMap::new();
        for ((index, id), dependency) in candidates {
            match verdict(dependency, answers, options.minimum_age_days, limit) {
                Verdict::Trusted => {}
                Verdict::NotChecked(reason) => {
                    unverified.insert(id, reason);
                }
                Verdict::Untrusted(rule, what) => result.untrusted.push(self.untrusted(&targets[*index], dependency, rule, &what)),
            }
        }
        result.untrusted.sort_by(|left, right| (&left.file, &left.package, left.rule).cmp(&(&right.file, &right.package, right.rule)));
        let distinct: BTreeSet<&PackageId> = candidates.keys().map(|(_, id)| id).filter(|id| !unverified.contains_key(id)).collect();
        for id in distinct {
            *result.checked.entry(id.ecosystem).or_default() += 1;
        }
        result.not_checked.extend(unverified.iter().map(|(id, reason)| NotChecked { subject: describe(id), reason: (*reason).to_owned() }));
    }

    fn untrusted(&self, target: &ScanTarget, dependency: &Dependency, rule: &'static str, what: &str) -> Untrusted {
        let file = if dependency.declared_in.is_empty() { &dependency.source } else { &dependency.declared_in };
        let line = self.manifests.read(&target.project.root, file).and_then(|text| declaration::line_of(&text, &dependency.id.name));
        Untrusted {
            file: if target.prefix.is_empty() { file.clone() } else { format!("{}/{file}", target.prefix) },
            line,
            package: dependency.id.clone(),
            rule,
            message: format!("{} {what}", describe(&dependency.id)),
        }
    }
}

enum Verdict {
    Trusted,
    NotChecked(&'static str),
    Untrusted(&'static str, String),
}

fn verdict(dependency: &Dependency, answers: &Answers, minimum_age_days: u32, limit: Instant) -> Verdict {
    let id = &dependency.id;
    if !answers.knows(id) {
        return if dependency.direct() {
            Verdict::Untrusted(UNKNOWN_PACKAGE, format!("is not known to the {} registry", id.ecosystem.osv_name()))
        } else {
            Verdict::NotChecked(UNKNOWN_TRANSITIVE)
        };
    }
    if minimum_age_days == 0 {
        return Verdict::Trusted;
    }
    match answers.published(id) {
        None => Verdict::NotChecked(NO_DATE),
        Some(published) if published > limit => Verdict::Untrusted(MINIMUM_RELEASE_AGE, format!("was published {published}, less than {minimum_age_days} days ago")),
        Some(_) => Verdict::Trusted,
    }
}
