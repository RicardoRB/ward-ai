//! Which bodies are too heavy, decided once in a run and before any key of the facts is made: the
//! keys of the other files follow the decision ([`Surfaces::marks`]). The counts of a file are read
//! from the cache; only for a file without them is the analyzer loaded and the bodies counted, and
//! the session then leaves out what was decided. The keys of the counts need the reads of the files
//! ([`Surfaces::macros`]) and no decision, so nothing here waits for itself. It takes no permit of
//! the work limit: the threads that wait for the decision may hold every one.
use super::Project;
use super::cache::framed_digest;
use super::code;
use super::large::{self, Candidate, LeftOut, Over};
use super::session::Session;
use super::surface::Marks;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

/// What a run decided.
#[derive(Default)]
pub(super) struct Decision {
    /// The bodies over the limit, by the path of their file.
    pub(super) over: BTreeMap<String, Vec<Over>>,
    /// What the decision adds to the keys.
    pub(super) marks: Marks,
    /// The paths of the files that had no counts in the cache.
    pub(super) asked: BTreeSet<String>,
    /// The paths of the files whose bodies were counted: a file that no crate holds has none.
    pub(super) counted: BTreeSet<String>,
}

impl Project {
    /// The decision of the run.
    pub(super) fn decided(&self) -> &Decision {
        // Read first: it shares out work, which must not come back here while the decision is made.
        self.surfaces();
        self.decided.get_or_init(|| self.decide())
    }

    /// What the facts of the file at `path` read of the other files, with what the run decided of
    /// their bodies: see [`Surfaces::of`].
    pub(super) fn file_digest(&self, path: &str) -> String {
        self.surfaces().of(path, &self.decided().marks)
    }

    /// The bodies left out of the database of `session`, settled once.
    pub(super) fn settled<'a>(&self, session: &'a Session) -> &'a LeftOut {
        let decision = self.decided();
        session.left_out.get_or_init(|| large::leave_out(&session.db, (&session.files, &session.tests), &decision.over))
    }

    /// The key the counts of the bodies of the file at `path` that start at `starts` are kept under:
    /// the facts' code, the toolchain, the file, those starts and what expands the macros they call
    /// ([`Surfaces::macros`]). Nothing else of the other files changes a count.
    fn count_key(&self, path: &str, text: &str, starts: &[u32]) -> String {
        let code = self.code.get_or_init(code::version);
        let starts: Vec<String> = starts.iter().map(u32::to_string).collect();
        framed_digest(&["rust-counts", code, &self.toolchain_key(), path, text, &starts.join(","), self.surfaces().macros()])
    }

    fn decide(&self) -> Decision {
        let surfaces = self.surfaces();
        let started = std::time::Instant::now();
        let mut decision = Decision::default();
        let (mut lacking, mut kept) = (Vec::new(), 0);
        for (path, heavy) in surfaces.heavy() {
            let Some(unit) = self.positions.get(path).map(|&position| &self.units[position]) else { continue };
            let key = self.cache.as_ref().map(|_| self.count_key(path, unit.text(), &heavy.starts));
            let known = key.as_ref().and_then(|key| large::decode(&self.cache.as_ref()?.read(key)?));
            match known {
                Some(over) => {
                    kept += heavy.starts.len();
                    decision.keep(path, over);
                }
                None => lacking.push(Candidate { path, starts: &heavy.starts, key }),
            }
        }
        let counted = self.count(&lacking, &mut decision);
        if !surfaces.heavy().is_empty() {
            log::debug!("event=rust_facts_bodies_counted counted={counted} kept={kept} elapsed_ms={}", started.elapsed().as_millis());
        }
        let starts = decision.over.iter().map(|(path, over)| (path.clone(), over.iter().map(|body| body.start).collect()));
        decision.marks = surfaces.marks(&starts.collect());
        decision
    }

    /// Loads the analyzer for the files `lacking` counts and counts their bodies; how many those are.
    /// Without a session none is over.
    fn count(&self, lacking: &[Candidate<'_>], decision: &mut Decision) -> usize {
        if lacking.is_empty() {
            return 0;
        }
        decision.asked = lacking.iter().map(|candidate| candidate.path.to_owned()).collect();
        // A load that starts here works out the crates of these files only, not of every one.
        if !self.loading.load(Ordering::SeqCst) && self.wanted.get().is_none() {
            self.claim_load(decision.asked.iter().cloned().collect());
        }
        let Some(session) = large::guarded("load", || self.session()).flatten() else { return 0 };
        let counts = large::count(&session.db, (&session.files, &session.tests), lacking, self.cache.as_deref());
        let mut bodies = 0;
        for (path, counted, over) in counts {
            bodies += counted;
            if counted > 0 {
                decision.counted.insert(path.clone());
            }
            decision.keep(&path, over);
        }
        bodies
    }
}

impl Decision {
    fn keep(&mut self, path: &str, over: Vec<Over>) {
        if !over.is_empty() {
            self.over.insert(path.to_owned(), over);
        }
    }
}
