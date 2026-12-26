//! The scenarios of the `dependency-trust` gate, with a fake for the registries.

use super::*;
use crate::application::vulnerability::ScanTarget;
use crate::domain::dependency::{Dependency, DependencyInventory, DependencyScope, DependencySource, Ecosystem, InventoryError, ModuleDependencies};
use crate::domain::gate::{GateOutcome, Severity, Status};
use crate::domain::project::{BuildTool, Project};
use crate::domain::test_support::dependency;
use crate::domain::trust::{ManifestTexts, PackageRegistries, RegistryUnavailable};
use crate::domain::vulnerability::instant::Instant;
use crate::domain::vulnerability::store::Clock;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const OLD: &str = "2020-01-01T00:00:00Z";
const YESTERDAY: &str = "2026-11-28T12:00:00Z";
const PACKAGE_JSON: &str = "{\n  \"dependencies\": {\n    \"left-pad\": \"1.3.0\",\n    \"left-padd\": \"1.0.0\"\n  }\n}";

struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> Instant {
        Instant::parse("2026-11-29T12:00:00Z").unwrap_or(Instant::EPOCH)
    }
}

/// Knows the published packages, records every name it is asked about, and can be down.
#[derive(Default)]
struct FakeRegistries {
    published: HashMap<(Ecosystem, String), BTreeMap<String, Instant>>,
    down: bool,
    asked: Mutex<Vec<String>>,
}

impl FakeRegistries {
    fn with(packages: &[(Ecosystem, &str, &str, &str)]) -> FakeRegistries {
        let mut fake = FakeRegistries::default();
        for (ecosystem, name, version, date) in packages {
            let dates = fake.published.entry((*ecosystem, (*name).to_owned())).or_default();
            dates.extend(Instant::parse(date).map(|date| ((*version).to_owned(), date)));
        }
        fake
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().map(|asked| asked.clone()).unwrap_or_default()
    }
}

impl PackageRegistries for FakeRegistries {
    fn unsupported(&self, _: Ecosystem, name: &str) -> Option<&'static str> {
        name.starts_with("gitlab.com/").then_some("only github.com is read")
    }

    fn releases(&self, ecosystem: Ecosystem, name: &str, versions: &BTreeSet<String>) -> Result<Option<BTreeMap<String, Instant>>, RegistryUnavailable> {
        if let Ok(mut asked) = self.asked.lock() {
            asked.push(name.to_owned());
        }
        if self.down {
            return Err(RegistryUnavailable("registry.example cannot be reached".to_owned()));
        }
        let known = self.published.get(&(ecosystem, name.to_owned()));
        Ok(known.map(|dates| dates.iter().filter(|(version, _)| versions.contains(*version)).map(|(version, date)| (version.clone(), *date)).collect()))
    }
}

struct FakeManifests;

impl ManifestTexts for FakeManifests {
    fn read(&self, _: &Path, file: &str) -> Option<String> {
        (file == "package.json").then(|| PACKAGE_JSON.to_owned())
    }
}

/// The inventory of each project, by its root.
struct Inventories(HashMap<PathBuf, Result<DependencyInventory, InventoryError>>);

impl DependencySource for Inventories {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        self.0[&project.root].clone()
    }
}

fn package(ecosystem: Ecosystem, name: &str, version: &str, direct: bool) -> Dependency {
    let declared_in = if direct { "package.json".to_owned() } else { String::new() };
    Dependency { source: "package-lock.json".to_owned(), declared_in, ..dependency(ecosystem, name, version, DependencyScope::Runtime, direct) }
}

fn npm(name: &str, version: &str) -> Dependency {
    package(Ecosystem::Npm, name, version, true)
}

fn inventory(dependencies: Vec<Dependency>) -> Result<DependencyInventory, InventoryError> {
    Ok(DependencyInventory::new(vec![ModuleDependencies::new("", dependencies)]))
}

fn options() -> TrustOptions {
    TrustOptions { offline: false, minimum_age_days: 2, internal: Vec::new() }
}

/// Runs the gate over the root project and the nested ones, each with its path prefix.
fn run_all(registries: &FakeRegistries, options: TrustOptions, projects: Vec<(&str, Result<DependencyInventory, InventoryError>)>) -> GateOutcome {
    let root = |prefix: &str| PathBuf::from("/work").join(prefix);
    let targets: Vec<ScanTarget> = projects.iter().map(|(prefix, _)| ScanTarget { project: Project::new(root(prefix), BuildTool::Npm, false), prefix: (*prefix).to_owned() }).collect();
    let source = Inventories(projects.into_iter().map(|(prefix, inventory)| (root(prefix), inventory)).collect());
    let scan = TrustScan { inventory: &source, registries, manifests: &FakeManifests, clock: &FixedClock };
    TrustGate { name: "trust".to_owned(), scan, options }.execute(&targets)
}

fn run(registries: &FakeRegistries, options: TrustOptions, dependencies: Vec<Dependency>) -> GateOutcome {
    run_all(registries, options, vec![("", inventory(dependencies))])
}

#[test]
fn a_declared_name_the_registry_does_not_know_fails_with_the_package_and_its_line() {
    let registries = FakeRegistries::with(&[(Ecosystem::Npm, "left-pad", "1.3.0", OLD)]);
    let outcome = run(&registries, options(), vec![npm("left-pad", "1.3.0"), npm("left-padd", "1.0.0")]);
    assert_eq!((outcome.status, outcome.errors, outcome.summary.as_str()), (Status::Failed, 1, "2 packages checked (npm 2), 1 untrusted"));
    let finding = &outcome.findings[0];
    assert_eq!((finding.rule.as_str(), finding.severity), ("ward:deps/unknown-package", Severity::Error));
    assert_eq!(finding.message, "npm left-padd 1.0.0 is not known to the npm registry");
    assert_eq!((finding.file.as_deref(), finding.line), (Some("package.json"), Some(4)));
}

#[test]
fn a_version_published_yesterday_fails_the_minimum_age_and_states_the_date() {
    let registries = FakeRegistries::with(&[(Ecosystem::Npm, "left-pad", "1.3.0", YESTERDAY)]);
    let outcome = run(&registries, options(), vec![npm("left-pad", "1.3.0")]);
    let finding = &outcome.findings[0];
    assert_eq!((outcome.status, finding.rule.as_str()), (Status::Failed, "ward:deps/minimum-release-age"));
    assert_eq!(finding.message, "npm left-pad 1.3.0 was published 2026-11-28T12:00:00Z, less than 2 days ago");
    assert_eq!(finding.line, Some(3));
}

#[test]
fn a_version_is_old_enough_from_the_minimum_age_on() {
    for (date, status) in [("2026-11-27T12:00:00Z", Status::Passed), ("2026-11-27T12:00:01Z", Status::Failed)] {
        let registries = FakeRegistries::with(&[(Ecosystem::Npm, "left-pad", "1.3.0", date)]);
        assert_eq!(run(&registries, options(), vec![npm("left-pad", "1.3.0")]).status, status, "{date}");
    }
}

#[test]
fn a_minimum_age_of_zero_turns_the_age_rule_off_and_keeps_the_other() {
    let registries = FakeRegistries::with(&[(Ecosystem::Npm, "left-pad", "1.3.0", YESTERDAY)]);
    let off = || TrustOptions { minimum_age_days: 0, ..options() };
    assert_eq!(run(&registries, off(), vec![npm("left-pad", "1.3.0")]).summary, "1 packages checked (npm 1), all trusted");
    assert_eq!(run(&registries, off(), vec![npm("left-padd", "1.0.0")]).status, Status::Failed);
}

#[test]
fn a_transitive_package_is_held_to_the_age_but_not_reported_as_unknown() {
    let registries = FakeRegistries::with(&[(Ecosystem::Npm, "deep", "2.0.0", YESTERDAY)]);
    let outcome = run(&registries, options(), vec![package(Ecosystem::Npm, "deep", "2.0.0", false), package(Ecosystem::Npm, "ghost", "1.0.0", false)]);
    assert_eq!((outcome.status, outcome.findings.len(), outcome.findings[0].file.as_deref()), (Status::Failed, 1, Some("package-lock.json")));
    assert_eq!(outcome.summary, "1 packages checked (npm 1), 1 untrusted; not checked: 1 (npm ghost 1.0.0): it is a transitive package not known to the registry");
}

#[test]
fn an_internal_name_is_neither_asked_nor_listed() {
    let registries = FakeRegistries::default();
    let internal = TrustOptions { internal: vec!["left-padd".to_owned(), "@company/*".to_owned()], ..options() };
    let outcome = run(&registries, internal, vec![npm("left-padd", "1.0.0"), npm("@company/ui", "3.0.0")]);
    assert_eq!((outcome.status, outcome.summary.as_str()), (Status::Passed, "0 packages checked"));
    assert_eq!(registries.asked(), Vec::<String>::new());
}

#[test]
fn a_package_that_cannot_be_checked_is_listed_with_its_reason_and_never_trusted() {
    let registries = FakeRegistries::with(&[(Ecosystem::Maven, "org.acme:lib", "1.0", "no date")]);
    let git = Dependency { released: false, ..npm("from-git", "1.0.0") };
    let outcome = run(&registries, options(), vec![git, package(Ecosystem::SwiftUrl, "gitlab.com/acme/lib", "1.0.0", true), package(Ecosystem::Maven, "org.acme:lib", "1.0", true)]);
    assert_eq!(outcome.status, Status::Passed);
    assert_eq!(
        outcome.summary,
        "0 packages checked; not checked: 1 (npm from-git 1.0.0): it is not from a registry (a Git, URL, path or snapshot source); \
         1 (SwiftURL gitlab.com/acme/lib 1.0.0): only github.com is read; \
         1 (Maven org.acme:lib 1.0): the registry gives no publication date for this version"
    );
    assert_eq!(registries.asked(), ["org.acme:lib"]);
}

#[test]
fn the_summary_names_five_packages_of_a_reason_and_counts_the_rest() {
    let ghosts = (1..=7).map(|number| package(Ecosystem::Npm, &format!("ghost-{number}"), "1.0.0", false)).collect();
    let outcome = run(&FakeRegistries::default(), options(), ghosts);
    assert!(outcome.summary.contains("not checked: 7 (npm ghost-1 1.0.0, ") && outcome.summary.contains("npm ghost-5 1.0.0, and 2 more): "), "{}", outcome.summary);
}

#[test]
fn offline_or_without_a_registry_the_gate_is_skipped_and_names_no_package() {
    let offline = run(&FakeRegistries::default(), TrustOptions { offline: true, ..options() }, vec![npm("left-padd", "1.0.0")]);
    assert_eq!((offline.status, offline.summary.as_str()), (Status::Skipped, "could not verify dependencies, offline: no registry was asked"));
    let down = FakeRegistries { down: true, ..FakeRegistries::default() };
    let unreachable = run(&down, options(), vec![npm("left-padd", "1.0.0")]);
    assert_eq!((unreachable.status, unreachable.findings.len()), (Status::Skipped, 0));
    assert_eq!(unreachable.summary, "could not verify dependencies, could not reach a registry: registry.example cannot be reached");
}

#[test]
fn a_nested_project_is_checked_with_the_root_and_each_name_is_asked_once() {
    let registries = FakeRegistries::with(&[(Ecosystem::Npm, "left-pad", "1.3.0", YESTERDAY)]);
    let same = || inventory(vec![npm("left-pad", "1.3.0")]);
    let outcome = run_all(&registries, options(), vec![("", same()), ("website", same())]);
    let files: Vec<Option<&str>> = outcome.findings.iter().map(|finding| finding.file.as_deref()).collect();
    assert_eq!(files, [Some("package.json"), Some("website/package.json")]);
    assert_eq!((outcome.summary.as_str(), registries.asked().len()), ("1 packages checked (npm 1), 2 untrusted", 1));
}

#[test]
fn an_unreadable_nested_project_is_listed_and_an_unreadable_root_is_an_error() {
    let stale = || Err(InventoryError::new("/work", "package-lock.json", "the lockfile is stale", "run `npm install`"));
    let registries = FakeRegistries::with(&[(Ecosystem::Npm, "left-pad", "1.3.0", OLD)]);
    let nested = run_all(&registries, options(), vec![("", inventory(vec![npm("left-pad", "1.3.0")])), ("website", stale())]);
    assert_eq!(nested.status, Status::Passed);
    assert_eq!(nested.summary, "1 packages checked (npm 1), all trusted; not checked: 1 (project website): its dependencies could not be read: package-lock.json: the lockfile is stale. Fix: run `npm install`");
    let root = run_all(&registries, options(), vec![("", stale())]);
    assert_eq!(root.status, Status::ExecutionError);
}

#[test]
fn a_package_one_module_declares_and_another_reaches_counts_as_declared() {
    let modules = vec![
        ModuleDependencies::new("a", vec![package(Ecosystem::Npm, "left-padd", "1.0.0", false)]),
        ModuleDependencies::new("b", vec![npm("left-padd", "1.0.0")]),
    ];
    let outcome = run_all(&FakeRegistries::default(), options(), vec![("", Ok(DependencyInventory::new(modules)))]);
    assert_eq!((outcome.status, outcome.findings.len()), (Status::Failed, 1));
}

#[test]
fn many_names_are_all_asked() {
    let names: Vec<String> = (0..50).map(|number| format!("pkg-{number}")).collect();
    let packages: Vec<(Ecosystem, &str, &str, &str)> = names.iter().map(|name| (Ecosystem::Npm, name.as_str(), "1.0.0", OLD)).collect();
    let registries = FakeRegistries::with(&packages);
    let outcome = run(&registries, options(), names.iter().map(|name| npm(name, "1.0.0")).collect());
    assert_eq!((outcome.summary.as_str(), registries.asked().len()), ("50 packages checked (npm 50), all trusted", 50));
}
