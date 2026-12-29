//! The two parts of a file's facts worked out at the same time, when both are sure to be asked and
//! the run has threads that no other file needs (#1406). Each part has its own gate, its own handle
//! of the database and its own semantics, so neither waits for the other.
use super::cache::Answer;
use super::{Part, Project};
use std::panic::resume_unwind;
use std::sync::PoisonError;

/// The stack of the thread that takes the second part: that of the run's workers.
const STACK_BYTES: usize = 8 * 1024 * 1024;

impl Project {
    /// Whether the run has more threads than files to work out, as after an edit, and `path` is one
    /// of those files.
    fn has_spare_threads(&self, path: &str) -> bool {
        let threads = self.limit.threads();
        threads > 1 && self.wanted.get().is_some_and(|wanted| wanted.len() < threads && wanted.iter().any(|file| file == path))
    }

    /// Notes that both parts of the file at `path` will be asked, when it has threads to spare.
    pub(super) fn expect_both(&self, path: &str) {
        if self.has_spare_threads(path) {
            self.expected.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_owned());
        }
    }

    /// The answers of the `parts` of the file at `path`, each with its part; none when one of them
    /// cannot be had. With threads to spare, the first time that both parts are sure to be asked, a
    /// thread of its own works out the other one beside the first.
    pub(super) fn answers_of(&self, path: &str, parts: &[Part]) -> Option<Vec<(Part, Answer)>> {
        let expected = self.expected.lock().unwrap_or_else(PoisonError::into_inner).remove(path);
        let both = expected || (parts.len() > 1 && self.has_spare_threads(path));
        let Some(&first) = parts.first().filter(|_| both) else { return self.one_by_one(path, parts) };
        let other = if first == Part::Typed { Part::Resolution } else { Part::Typed };
        std::thread::scope(|scope| {
            let beside = std::thread::Builder::new().name("ward-rust-facts".to_owned()).stack_size(STACK_BYTES).spawn_scoped(scope, move || drop(self.answers(path, other)));
            let answer = self.answers(path, first);
            if let Some(Err(payload)) = beside.ok().map(std::thread::ScopedJoinHandle::join) {
                resume_unwind(payload);
            }
            answer
        })?;
        self.one_by_one(path, parts)
    }

    fn one_by_one(&self, path: &str, parts: &[Part]) -> Option<Vec<(Part, Answer)>> {
        parts.iter().map(|&part| Some((part, self.answers(path, part)?))).collect()
    }
}
