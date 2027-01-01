//! The warm cache of the facts (#1249): the answers of the last files of this run, the facts the
//! cache keeps for the same inputs, the key they are kept under, and the cached read of the
//! declarations of each file.
use super::{ANALYZER, Part, Project, code, stored, surface::{self, Surfaces}};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::port::{AnalysisCache, WorkLimit, phase};
use ward_analysis_api::domain::types::SpanFacts;

/// The facts of one part of a file, by span key.
pub(super) type Answer = Arc<BTreeMap<String, SpanFacts>>;

/// How many answers are kept. The files of a run are asked for in turn by the threads of the run,
/// each file by all its rules together, so the answers of the last few files serve every rule and the
/// answer of every expression of a project (more memory than the analyzer's database) is not kept.
const KEPT_ANSWERS: usize = 48;

/// The cache and the key an answer is kept under.
type Stored<'a> = (&'a Arc<dyn AnalysisCache>, String);

/// The latest answers, the oldest dropped first.
#[derive(Default)]
pub(super) struct Recent {
    by_file: BTreeMap<(String, Part), Answer>,
    order: VecDeque<(String, Part)>,
}

impl Recent {
    fn get(&self, key: &(String, Part)) -> Option<Answer> {
        self.by_file.get(key).map(Arc::clone)
    }

    fn insert(&mut self, key: (String, Part), answer: Answer) {
        if self.by_file.insert(key.clone(), answer).is_none() {
            self.order.push_back(key);
        }
        while self.order.len() > KEPT_ANSWERS {
            if let Some(oldest) = self.order.pop_front() {
                self.by_file.remove(&oldest);
            }
        }
    }
}

/// The gate of each key whose work is under way: its thread holds it.
type Gates = BTreeMap<(String, Part), Arc<Mutex<()>>>;

/// The work of this run that is under way, so that each is done by one thread at a time.
#[derive(Default)]
pub(super) struct Flights(Mutex<Gates>);

impl Flights {
    /// What `known` gives for `key`, else what `work` gives, which only one thread at a time runs
    /// for a key: the others wait, without their permit of `limit`, and then ask `known` again.
    /// `work` has to record what it gives where `known` reads it, and must ask for nothing that
    /// waits here. A thread whose `work` panics or gives none leaves the key to the next one.
    fn once<R>(&self, key: &(String, Part), limit: &WorkLimit, known: impl Fn() -> Option<R>, work: impl FnOnce() -> Option<R>) -> Option<R> {
        loop {
            if let Some(found) = known() {
                return Some(found);
            }
            let gate = Arc::clone(self.0.lock().unwrap_or_else(PoisonError::into_inner).entry(key.clone()).or_default());
            let _held = match gate.try_lock() {
                Ok(held) => held,
                Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
                Err(TryLockError::WouldBlock) => {
                    limit.lending(|| drop(gate.lock()));
                    continue;
                }
            };
            // Another thread may have finished between the look and the claim.
            let done = known().or_else(work);
            if done.is_some() {
                self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(key);
            }
            return done;
        }
    }
}

/// The digest of `parts`, each framed by its length.
pub(super) fn framed_digest(parts: &[&str]) -> String {
    let mut framed = String::new();
    for part in parts {
        framed.push_str(&part.chars().count().to_string());
        framed.push(':');
        framed.push_str(part);
        framed.push(';');
    }
    sha256(&framed)
}

/// The key the read of the declarations of `unit` is kept under: its content and the facts' code.
fn surface_key(code: &str, unit: &SourceUnit) -> String {
    sha256(&format!("rust-surface;{code};{}", unit.text()))
}

impl Project {
    /// The facts of one part of the file at `path`: those of this run, else those the cache keeps
    /// for the same inputs, else worked out (which loads the analyzer) and kept for the next run.
    /// The threads that ask for the same ones at once wait for one of them to work them out.
    pub(super) fn answers(&self, path: &str, part: Part) -> Option<Answer> {
        let key = (path.to_owned(), part);
        let unit = &self.units[*self.positions.get(path)?];
        let known = || self.answers.lock().unwrap_or_else(PoisonError::into_inner).get(&key);
        self.flights.once(&key, &self.limit, known, || {
            let stored = self.cache.as_ref().map(|cache| (cache, self.stored_key(unit, part)));
            let answer = match self.kept_answer(path, part, stored.as_ref()) {
                Some(answer) => answer,
                None => self.fresh_answer(unit, part, stored.as_ref())?,
            };
            self.answers.lock().unwrap_or_else(PoisonError::into_inner).insert(key.clone(), Arc::clone(&answer));
            Some(answer)
        })
    }

    /// The answer the cache keeps under the key of this run's inputs.
    fn kept_answer(&self, path: &str, part: Part, stored: Option<&Stored<'_>>) -> Option<Answer> {
        let (cache, stored_key) = stored?;
        let answer = stored::decode(&cache.read(stored_key)?)?;
        log::debug!("event=rust_facts_cache outcome=hit path={path} part={}", part.name());
        Some(Arc::new(answer))
    }

    /// Works the answer out and writes it to the cache.
    fn fresh_answer(&self, unit: &SourceUnit, part: Part, stored: Option<&Stored<'_>>) -> Option<Answer> {
        log::debug!("event=rust_facts_cache outcome=miss path={} part={}", unit.path(), part.name());
        let answer = Arc::new(self.worked_out(unit, part)?);
        if let Some((cache, stored_key)) = stored
            && let Some(text) = stored::encode(&answer)
        {
            cache.write(stored_key, &text);
        }
        Some(answer)
    }

    /// The key the facts of one part of `unit` are kept under: the facts' code, the toolchain, the
    /// file, and what it reads of the other files. The rules of the run are not in it.
    pub(super) fn stored_key(&self, unit: &SourceUnit, part: Part) -> String {
        let code = self.code.get_or_init(code::version);
        let surfaces = self.surfaces();
        framed_digest(&["rust-facts", code, &self.toolchain_key(), unit.path(), unit.text(), &self.file_digest(unit.path()), surfaces.global(), part.name()])
    }

    /// The key that says a run has missed `unit` as it is, with what its facts read of the other
    /// files: a file without it is one that no run has analysed like this.
    pub(super) fn missed_key(&self, unit: &SourceUnit) -> String {
        let surfaces = self.surfaces();
        framed_digest(&["rust-missed", unit.path(), unit.text(), &self.file_digest(unit.path()), surfaces.global()])
    }

    /// Whether `cache` keeps no facts of either part of `unit`.
    pub(super) fn lacks_facts(&self, cache: &dyn AnalysisCache, unit: &SourceUnit) -> bool {
        ![Part::Resolution, Part::Typed].iter().any(|part| cache.contains(&self.stored_key(unit, *part)))
    }

    /// What the facts of the standard library depend on: the sysroot, the size and time of the
    /// `core` source of the toolchain (an update in place changes them) and the analyzer's version.
    /// The result of a file is cached under it, so a run on the same toolchain reads nothing of the
    /// standard library for a file whose result is cached.
    pub(super) fn toolchain_key(&self) -> String {
        let Some((sysroot, library)) = self.toolchain() else { return format!("no-rust-src:{ANALYZER}") };
        let stamp = std::fs::metadata(library.join("core/src/lib.rs")).ok().map(|core| {
            let seconds = core.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map(|elapsed| elapsed.as_secs());
            format!("{}:{seconds:?}", core.len())
        });
        format!("{}:{stamp:?}:{ANALYZER}", sysroot.display())
    }

    /// Whether a run may have seen the text of `unit`: the cache holds the read of its
    /// declarations. When it does not, no entry holds a miss or facts of this text, so
    /// [`Self::lacks_facts`] is true and no [`Self::missed_key`] exists. Both of those keys hold
    /// the text and are made from [`Self::surfaces`], which writes this entry for every file
    /// before it returns. So no such entry is written without it, whatever the other files declare.
    /// Should the cache lose this entry and keep one of those, or not take it, a load is started
    /// that no file may need; no answer changes.
    pub(super) fn seen(&self, cache: &dyn AnalysisCache, unit: &SourceUnit) -> bool {
        cache.contains(&surface_key(self.code.get_or_init(code::version), unit))
    }

    /// The read of the declarations of `unit`: kept in the cache under the file's content and the
    /// facts' code, so a warm run parses only the files that changed.
    fn read_surface(&self, unit: &SourceUnit) -> surface::Read {
        let Some(cache) = &self.cache else { return surface::read(unit.text()) };
        let key = surface_key(self.code.get_or_init(code::version), unit);
        if let Some(read) = cache.read(&key).and_then(|text| surface::Read::decode(&text)) {
            return read;
        }
        let read = surface::read(unit.text());
        cache.write(&key, &read.encode());
        read
    }

    pub(super) fn surfaces(&self) -> &Surfaces {
        self.surfaces.get_or_init(|| {
            phase(self.work.as_ref(), "rules: rust declarations", || {
                let started = std::time::Instant::now();
                let reads = self.limit.map(&self.units, |unit| (unit.path().to_owned(), self.read_surface(unit)));
                let toolchain = self.toolchain_key();
                log::debug!("event=rust_facts_surfaces files={} elapsed_ms={}", reads.len(), started.elapsed().as_millis());
                Surfaces::new(reads, &self.manifests, &toolchain)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    fn key(index: usize) -> (String, Part) {
        (format!("src/file{index}.rs"), Part::Typed)
    }

    fn answer() -> Answer {
        Arc::new(BTreeMap::new())
    }

    #[test]
    fn the_answers_of_the_last_files_are_kept_and_the_oldest_is_dropped_first() {
        let mut recent = Recent::default();
        let answers: Vec<Answer> = (0..=KEPT_ANSWERS).map(|_| answer()).collect();
        for (index, answer) in answers.iter().enumerate().take(KEPT_ANSWERS) {
            recent.insert(key(index), Arc::clone(answer));
        }
        assert!((0..KEPT_ANSWERS).all(|index| recent.get(&key(index)).is_some_and(|kept| Arc::ptr_eq(&kept, &answers[index]))), "a full cache keeps every answer");
        recent.insert(key(KEPT_ANSWERS), Arc::clone(&answers[KEPT_ANSWERS]));
        assert!(recent.get(&key(0)).is_none(), "the oldest answer is dropped");
        assert!((1..=KEPT_ANSWERS).all(|index| recent.get(&key(index)).is_some()), "the others stay");
        assert_eq!(recent.by_file.len(), KEPT_ANSWERS);
        assert_eq!(recent.order.len(), KEPT_ANSWERS);
    }

    #[test]
    fn an_answer_for_a_file_that_is_kept_replaces_it_without_taking_a_second_place() {
        let mut recent = Recent::default();
        let (first, second) = (answer(), answer());
        recent.insert(key(0), Arc::clone(&first));
        recent.insert(key(0), Arc::clone(&second));
        assert!(recent.get(&key(0)).is_some_and(|kept| Arc::ptr_eq(&kept, &second)));
        assert_eq!(recent.order.len(), 1);
        for index in 1..KEPT_ANSWERS {
            recent.insert(key(index), answer());
        }
        assert!(recent.get(&key(0)).is_some(), "the replaced answer is still within the last answers");
        recent.insert(key(KEPT_ANSWERS), answer());
        assert!(recent.get(&key(0)).is_none());
    }

    #[test]
    fn the_two_parts_of_a_file_are_kept_apart() {
        let mut recent = Recent::default();
        let (names, types) = (answer(), answer());
        recent.insert(("src/lib.rs".to_owned(), Part::Resolution), Arc::clone(&names));
        recent.insert(("src/lib.rs".to_owned(), Part::Typed), Arc::clone(&types));
        assert!(recent.get(&("src/lib.rs".to_owned(), Part::Resolution)).is_some_and(|kept| Arc::ptr_eq(&kept, &names)));
        assert!(recent.get(&("src/lib.rs".to_owned(), Part::Typed)).is_some_and(|kept| Arc::ptr_eq(&kept, &types)));
        assert!(recent.get(&("src/other.rs".to_owned(), Part::Typed)).is_none());
    }

    /// Asks `flights` for `key` on `threads` threads at once, on a limit of `limit`, with work that
    /// lasts a while, and counts how often it ran.
    fn asked_at_once(limit: &WorkLimit, threads: usize) -> usize {
        let (flights, ran, known) = (Flights::default(), AtomicUsize::new(0), Mutex::new(None));
        let asked: Vec<usize> = (0..threads).collect();
        let answers = limit.map(&asked, |_| {
            flights.once(&key(0), limit, || *known.lock().expect("known"), || {
                ran.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(50));
                *known.lock().expect("known") = Some(7);
                Some(7)
            })
        });
        assert_eq!(answers, vec![Some(7); threads]);
        ran.load(Ordering::SeqCst)
    }

    /// Fails when `task` has not ended after half a minute.
    fn ends(task: impl FnOnce() + Send + 'static) {
        let (done, ended) = mpsc::channel();
        std::thread::spawn(move || {
            task();
            done.send(()).expect("send");
        });
        ended.recv_timeout(Duration::from_secs(30)).expect("the work ends");
    }

    #[test]
    fn one_of_the_threads_that_ask_for_a_key_at_once_does_the_work() {
        ends(|| {
            for threads in [1, 2, 4] {
                let limit = WorkLimit::new(threads).expect("limit");
                assert_eq!(asked_at_once(&limit, 8), 1, "{threads} threads");
                assert_eq!(limit.map(&[1], |item| *item), [1], "the permits are back");
            }
        });
    }

    #[test]
    fn work_that_panics_or_gives_nothing_leaves_the_key_to_the_next_thread() {
        ends(|| {
            let (flights, limit) = (Flights::default(), WorkLimit::serial());
            assert_eq!(flights.once(&key(0), &limit, || None::<u8>, || None), None);
            let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| flights.once(&key(0), &limit, || None::<u8>, || panic!("the rule stops"))));
            assert!(panicked.is_err());
            assert_eq!(flights.once(&key(0), &limit, || None, || Some(2)), Some(2));
        });
    }
}
