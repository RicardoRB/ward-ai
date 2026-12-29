//! The facts of a file worked out ahead of its rules and its two parts at the same time, when the
//! run has threads that no other file needs (#1406). Each part has its own gate, its own handle
//! of the database and its own semantics, so neither waits for the other.
use super::cache::Answer;
use super::{Part, Project};
use std::panic::resume_unwind;

/// The stack of the thread that takes the second part: that of the run's workers.
const STACK_BYTES: usize = 8 * 1024 * 1024;

impl Project {
    /// Whether the run has more threads than files to work out, as after an edit, and `path` is one
    /// of those files.
    fn has_spare_threads(&self, path: &str) -> bool {
        let threads = self.limit.threads();
        threads > 1 && self.wanted.get().is_some_and(|wanted| wanted.len() < threads && wanted.iter().any(|file| file == path))
    }

    /// Works out the `parts` of the file at `path` that the rules will ask, when the run has
    /// threads to spare: an ask waits for the part under way.
    pub(super) fn work_ahead(&self, path: &str, parts: &[Part]) {
        if self.has_spare_threads(path) {
            drop(self.answers_of(path, parts));
        }
    }

    /// The answers of the `parts` of the file at `path`, each with its part; none when one of them
    /// cannot be had. With threads to spare and both parts asked, a thread of its own works out the
    /// second beside the first.
    pub(super) fn answers_of(&self, path: &str, parts: &[Part]) -> Option<Vec<(Part, Answer)>> {
        let (&[first, other], true) = (parts, self.has_spare_threads(path)) else { return self.one_by_one(path, parts) };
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
