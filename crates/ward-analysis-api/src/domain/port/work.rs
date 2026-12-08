//! Times the work of a file, when the caller wants it timed.

/// The phase of the work on a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePhase {
    /// Parsing.
    Parse,
    /// Analysis.
    Analysis,
}

/// Records how long the work on one file takes.
pub trait FileWork: Send + Sync {
    /// Runs `work`, timing it under `path`, `phase` and `label`.
    fn run(&self, path: &str, phase: FilePhase, label: &str, work: &mut dyn FnMut());

    /// Runs `wait`, which waits for other work and is not charged to a file.
    fn waiting(&self, wait: &mut dyn FnMut()) {
        wait();
    }

    /// A run over `files` files starts.
    fn begin(&self, _files: usize) {}

    /// The work on the file at `path` is done, read from the cache or analysed.
    fn done(&self, _path: &str) {}
}

/// Runs `work` through `file_work` and returns what it returns, or none when `file_work` did not
/// run it.
pub fn time<T>(
    file_work: &dyn FileWork,
    path: &str,
    phase: FilePhase,
    label: &str,
    work: impl FnOnce() -> T,
) -> Option<T> {
    let mut work = Some(work);
    let mut result = None;
    file_work.run(path, phase, label, &mut || {
        result = work.take().map(|run| run());
    });
    result
}

/// A [`FileWork`] that times nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct UntimedFileWork;

impl FileWork for UntimedFileWork {
    fn run(&self, _path: &str, _phase: FilePhase, _label: &str, work: &mut dyn FnMut()) {
        work();
    }
}
