//! The handles of the loaded database, and the release of what it keeps (#1359). The analyzer caps
//! how many syntax trees, macro expansions and bodies it keeps, but applies the caps only when an
//! input changes, which never happens in a check: without this the trees of every file and macro
//! call that a fact read would stay until the run ends.
use ra_ap_ide_db::{RootDatabase, base_db::salsa::Database as _};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError, RwLock};
use ward_analysis_api::domain::port::WorkLimit;

/// How many questions are answered between two releases. What the caps drop is worked out again
/// when a later question reads it.
pub(super) const ANSWERS_PER_RELEASE: usize = 200;

/// The loaded database. Each question is asked of a handle of its own, so the files of the project
/// are answered at the same time; a release waits until no handle is left.
pub(super) struct Handles {
    db: Mutex<RootDatabase>,
    /// Read by every question while its handle lives, written by a release.
    asking: RwLock<()>,
    answered: AtomicUsize,
    every: usize,
}

impl Handles {
    /// The handles of `db`, which releases what it keeps after every `every` questions; 0 never does.
    pub(super) fn new(db: RootDatabase, every: usize) -> Self {
        Self { db: Mutex::new(db), asking: RwLock::new(()), answered: AtomicUsize::new(0), every }
    }

    /// What `question` gives of a handle of the database. `question` must not ask another one, and
    /// must not wait for a permit of `limit`: a release that waits for it holds back the next
    /// questions, whose threads may hold every permit.
    pub(super) fn ask<R>(&self, limit: &WorkLimit, question: impl FnOnce(&RootDatabase) -> R) -> R {
        let answer = {
            let _asking = self.asking.read().unwrap_or_else(PoisonError::into_inner);
            // Declared after the guard, so the handle is gone before the guard is.
            let db = self.db.lock().unwrap_or_else(PoisonError::into_inner).clone();
            question(&db)
        };
        let answered = self.answered.fetch_add(1, Ordering::SeqCst) + 1;
        if self.every > 0 && answered.is_multiple_of(self.every) {
            limit.lending(|| self.release());
        }
        answer
    }

    /// Changes the database, once no handle of it is left. It waits for every question, so it must
    /// not be called from one.
    pub(super) fn change(&self, change: impl FnOnce(&mut RootDatabase)) {
        let _alone = self.asking.write().unwrap_or_else(PoisonError::into_inner);
        change(&mut self.db.lock().unwrap_or_else(PoisonError::into_inner));
    }

    fn release(&self) {
        let _alone = self.asking.write().unwrap_or_else(PoisonError::into_inner);
        let started = std::time::Instant::now();
        // No handle is left but this one, so the database has nothing to cancel or to wait for.
        self.db.lock().unwrap_or_else(PoisonError::into_inner).trigger_lru_eviction();
        log::debug!("event=rust_facts_released elapsed_ms={}", started.elapsed().as_millis());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn questions_on_many_threads_end_while_releases_run_between_them() {
        let (done, ended) = mpsc::channel();
        std::thread::spawn(move || {
            let (handles, limit) = (Handles::new(RootDatabase::new(None), 3), WorkLimit::new(4).expect("limit"));
            let asked: Vec<usize> = (0..200).collect();
            let answers = limit.map(&asked, |&question| handles.ask(&limit, |_| question));
            done.send(answers == asked).expect("send");
        });
        assert!(ended.recv_timeout(Duration::from_secs(60)).expect("the questions end"));
    }
}
