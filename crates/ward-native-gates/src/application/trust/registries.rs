//! Asks the registries about each package name once, several names at the same time.

use crate::domain::dependency::{Ecosystem, PackageId};
use crate::domain::trust::{PackageRegistries, RegistryUnavailable};
use crate::domain::vulnerability::instant::Instant;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

const WORKERS: usize = 8;

type Name = (Ecosystem, String);

/// What the registries said: per name, the publication dates of its versions, or `None` when unknown.
pub(super) struct Answers(BTreeMap<Name, Option<BTreeMap<String, Instant>>>);

impl Answers {
    pub(super) fn knows(&self, id: &PackageId) -> bool {
        self.dates(id).is_some()
    }

    pub(super) fn published(&self, id: &PackageId) -> Option<Instant> {
        self.dates(id)?.get(&id.version).copied()
    }

    fn dates(&self, id: &PackageId) -> Option<&BTreeMap<String, Instant>> {
        self.0.get(&(id.ecosystem, id.name.clone()))?.as_ref()
    }
}

/// Stops at the first registry that cannot be asked: nothing is verified then.
pub(super) fn ask<'p>(registries: &dyn PackageRegistries, packages: impl Iterator<Item = &'p PackageId>, dates: bool) -> Result<Answers, RegistryUnavailable> {
    let mut names: BTreeMap<Name, BTreeSet<String>> = BTreeMap::new();
    for id in packages {
        let versions = names.entry((id.ecosystem, id.name.clone())).or_default();
        if dates {
            versions.insert(id.version.clone());
        }
    }
    let questions: Vec<(Name, BTreeSet<String>)> = names.into_iter().collect();
    let next = AtomicUsize::new(0);
    let work = || {
        let mut answers = Vec::new();
        while let Some((name, versions)) = questions.get(next.fetch_add(1, Ordering::Relaxed)) {
            let answer = registries.releases(name.0, &name.1, versions).inspect_err(|_| next.store(questions.len(), Ordering::Relaxed))?;
            answers.push((name.clone(), answer));
        }
        Ok(answers)
    };
    let mut all = BTreeMap::new();
    thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS.min(questions.len())).map(|_| scope.spawn(work)).collect();
        for worker in workers {
            all.extend(worker.join().unwrap_or_else(|_| Err(RegistryUnavailable("a registry request ended unexpectedly".to_owned())))?);
        }
        Ok(Answers(all))
    })
}
