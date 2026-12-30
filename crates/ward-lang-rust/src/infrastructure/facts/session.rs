//! The loaded analyzer database (#1248) and the work of asking it for the facts of one part of a
//! file; the cache around that work is in `cache.rs`.
use super::cache::framed_digest;
use super::eviction::Handles;
use super::large::{self, Candidate, LeftOut, Unread};
use super::{Part, Project, code, queries, tools, typed, workspace, gate};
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
        // Before the first question, which could infer a body that the analyzer must not see.
        let left_out = self.settled(session);
        let answer = session.db.ask(&self.limit, |db| match part {
            Part::Resolution => self.resolution(db, (session, left_out), unit),
            Part::Typed => self.typed(db, (session, left_out), unit),
        });
        log::debug!("event=rust_facts_answered path={path} part={} elapsed_ms={}", part.name(), started.elapsed().as_millis());
        // A file outside every crate of the loaded project has no facts, and that is kept too.
        Some(answer.unwrap_or_default())
    }

    /// The bodies left out of the database of `session`, settled once.
    pub(super) fn settled<'a>(&self, session: &'a Session) -> &'a LeftOut {
        session.left_out.get_or_init(|| {
            let candidates = self.surfaces().heavy().iter().filter_map(|(path, heavy)| {
                let unit = &self.units[*self.positions.get(path)?];
                let key = self.cache.as_ref().map(|_| self.count_key(unit, &heavy.starts));
                Some(Candidate { unit, file: *session.files.get(path)?, starts: &heavy.starts, key })
            });
            large::settle(&session.db, (&session.files, &session.tests), candidates.collect(), self.cache.as_deref())
        })
    }

    /// The key the counts of the bodies of `unit` that start at `starts` are kept under: the facts'
    /// code, the toolchain, the file, those starts and what expands the macros they call
    /// ([`Surfaces::macros`]). Nothing else of the other files changes a count.
    pub(super) fn count_key(&self, unit: &SourceUnit, starts: &[u32]) -> String {
        let code = self.code.get_or_init(code::version);
        let starts: Vec<String> = starts.iter().map(u32::to_string).collect();
        framed_digest(&["rust-counts", code, &self.toolchain_key(), unit.path(), unit.text(), &starts.join(","), self.surfaces().macros()])
    }

    fn resolution(&self, db: &RootDatabase, (session, left_out): (&Session, &LeftOut), unit: &SourceUnit) -> Option<BTreeMap<String, SpanFacts>> {
        let context = queries::Context { db, files: &session.files, apart: &session.apart, tests: &session.tests, surfaces: self.surfaces(), hidden: &self.hidden, left_out };
        queries::answer(&context, unit.path(), unit.text())
    }

    fn typed(&self, db: &RootDatabase, (session, left_out): (&Session, &LeftOut), unit: &SourceUnit) -> Option<BTreeMap<String, SpanFacts>> {
        let path = unit.path();
        let spelling = |name: &str| self.surfaces().spelling(name).filter_map(|other| session.files.get(other).copied()).collect();
        let candidates = self.surfaces().heavy().iter().filter_map(|(path, heavy)| Some((*session.files.get(path)?, heavy))).collect();
        typed::answer(db, (&session.files, &session.libs, &Unread { left_out, candidates }), path, unit.text(), &spelling, self.parsed_manifests())
    }
}

#[cfg(test)]
mod tests;
