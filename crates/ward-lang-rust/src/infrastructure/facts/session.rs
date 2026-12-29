//! The loaded analyzer database (#1248) and the work of asking it for the facts of one part of a
//! file; the cache around that work is in `cache.rs`.
use super::eviction::Handles;
use super::large::{self, LeftOut};
use super::{Part, Project, queries, tools, typed, workspace, gate};
use ra_ap_ide_db::RootDatabase;
use ra_ap_vfs::FileId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::port::phase;
use ward_analysis_api::domain::types::SpanFacts;

/// The loaded database and what the files and libraries of the project are in it.
pub(super) struct Session {
    pub(super) db: Handles,
    pub(super) files: BTreeMap<String, FileId>,
    /// The root files of the libraries.
    libs: BTreeSet<FileId>,
    /// The root files of the tests, benches and examples.
    tests: BTreeSet<FileId>,
    /// The files whose source root holds only tests, benches and examples, with their root.
    apart: BTreeMap<FileId, usize>,
    /// The bodies left out of the database, settled before the first question.
    left_out: OnceLock<LeftOut>,
}

#[cfg(test)]
impl Session {
    /// What the database no longer holds, once a question has settled it.
    pub(super) fn left_out(&self) -> Option<&LeftOut> {
        self.left_out.get()
    }
}

impl Project {
    /// The project loaded once, when the first file asks, and its crates' name tables worked out
    /// (the standard library's among them) so that the time of it is one named phase of the run;
    /// none when it cannot be loaded.
    pub(super) fn session(&self) -> Option<&Session> {
        self.session.get_or_init(|| phase(self.work.as_ref(), "rules: rust compiler facts", || self.load())).as_ref()
    }

    fn load(&self) -> Option<Session> {
        let started = std::time::Instant::now();
        let units: Vec<(&str, &str)> = self.units.iter().map(|unit| (unit.path(), unit.text())).collect();
        match workspace::load(&units, &self.manifests, self.toolchain()) {
            Ok(mut loaded) => {
                let loaded_in = started.elapsed().as_millis();
                tools::register(&mut loaded.db, &units);
                let wanted = self.wanted.get().map(|paths| paths.iter().filter_map(|path| loaded.files.get(path).copied()).collect::<Vec<_>>());
                queries::prepare(&loaded.db, wanted.as_deref());
                log::debug!("event=rust_facts_loaded files={} loaded_ms={loaded_in} elapsed_ms={}", units.len(), started.elapsed().as_millis());
                Some(Session { db: Handles::new(loaded.db, self.release_every), files: loaded.files, libs: loaded.libs, tests: loaded.tests, apart: loaded.apart, left_out: OnceLock::new() })
            }
            Err(reason) => {
                log::info!("event=rust_facts_unavailable reason={reason} files={}", units.len());
                None
            }
        }
    }

    /// The manifests parsed once, not again for each file.
    fn parsed_manifests(&self) -> &gate::msrv::Parsed {
        self.parsed.get_or_init(|| gate::msrv::parse(&self.manifests))
    }

    /// The facts of one part of `unit` from the analyzer.
    pub(super) fn worked_out(&self, unit: &SourceUnit, part: Part) -> Option<BTreeMap<String, SpanFacts>> {
        let path = unit.path();
        let session = self.session()?;
        let started = std::time::Instant::now();
        // Read before the question: it takes permits of the work limit, which no question may wait for.
        let surfaces = self.surfaces();
        // Before the first question, which could infer a body that the analyzer must not see.
        let left_out = session.left_out.get_or_init(|| large::settle(&session.db, &session.files, &session.tests, surfaces.heavy()));
        let answer = session.db.ask(&self.limit, |db| match part {
            Part::Resolution => self.resolution(db, (session, left_out), unit),
            Part::Typed => self.typed(db, (session, left_out), unit),
        });
        log::debug!("event=rust_facts_answered path={path} part={} elapsed_ms={}", part.name(), started.elapsed().as_millis());
        // A file outside every crate of the loaded project has no facts, and that is kept too.
        Some(answer.unwrap_or_default())
    }

    fn resolution(&self, db: &RootDatabase, (session, left_out): (&Session, &LeftOut), unit: &SourceUnit) -> Option<BTreeMap<String, SpanFacts>> {
        let context = queries::Context { db, files: &session.files, apart: &session.apart, tests: &session.tests, surfaces: self.surfaces(), hidden: &self.hidden, left_out };
        queries::answer(&context, unit.path(), unit.text())
    }

    fn typed(&self, db: &RootDatabase, (session, left_out): (&Session, &LeftOut), unit: &SourceUnit) -> Option<BTreeMap<String, SpanFacts>> {
        let path = unit.path();
        let spelling = |name: &str| self.surfaces().spelling(name).filter_map(|other| session.files.get(other).copied()).collect();
        typed::answer(db, (&session.files, &session.libs, left_out), path, unit.text(), &spelling, gate::msrv::of_file(self.parsed_manifests(), path))
    }
}

#[cfg(test)]
mod tests;
