//! Limits how many files are analysed at once.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::any::Any;
use std::panic::resume_unwind;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

const STACK_BYTES: usize = 8 * 1024 * 1024;

/// A fixed number of permits that threads hold while they analyse a file. A thread that waits for
/// other work lends its permit through [`WorkLimit::map`].
pub struct WorkLimit {
    threads: usize,
    free: Mutex<usize>,
    released: Condvar,
    holders: Mutex<HashSet<ThreadId>>,
}

/// A permit that goes back when it is dropped, also when the work panics.
struct Permit<'a>(&'a WorkLimit);

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.release();
    }
}

/// The permit of a thread in `holders`: it goes back unless the thread lent it and has not taken it
/// back.
struct Holding<'a> {
    limit: &'a WorkLimit,
    thread: ThreadId,
}

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        if locked(&self.limit.holders).remove(&self.thread) {
            self.limit.release();
        }
    }
}

/// Ends the call on the first failed item: the other workers take no further item.
struct StopOnPanic<'a> {
    next: &'a AtomicUsize,
    total: usize,
}

impl Drop for StopOnPanic<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.next.store(self.total, Ordering::SeqCst);
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl WorkLimit {
    /// A limit of `threads` permits, or none when `threads` is 0.
    #[must_use]
    pub fn new(threads: usize) -> Option<Self> {
        (threads >= 1).then(|| Self {
            threads,
            free: Mutex::new(threads),
            released: Condvar::new(),
            holders: Mutex::new(HashSet::new()),
        })
    }

    /// A limit of one permit.
    #[must_use]
    pub fn serial() -> Self {
        Self {
            threads: 1,
            free: Mutex::new(1),
            released: Condvar::new(),
            holders: Mutex::new(HashSet::new()),
        }
    }

    /// The number of permits.
    #[must_use]
    pub const fn threads(&self) -> usize {
        self.threads
    }

    fn wait_for_permit(&self) {
        let mut free = locked(&self.free);
        while *free == 0 {
            free = self.released.wait(free).unwrap_or_else(PoisonError::into_inner);
        }
        *free -= 1;
    }

    fn acquire(&self) -> Permit<'_> {
        self.wait_for_permit();
        Permit(self)
    }

    fn release(&self) {
        *locked(&self.free) += 1;
        self.released.notify_one();
    }

    /// Runs `task` while holding a permit.
    pub fn holding<R>(&self, task: impl FnOnce() -> R) -> R {
        self.wait_for_permit();
        let thread = thread::current().id();
        locked(&self.holders).insert(thread);
        let _holding = Holding { limit: self, thread };
        task()
    }

    /// Applies `work` to every item on up to `threads` worker threads, each holding a permit while
    /// it works, and returns the results in the order of the items. The calling thread lends its
    /// permit, if it holds one, until the items are done. A panic in `work` ends the call and is
    /// raised again here.
    pub fn map<T: Sync, R: Send>(&self, items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
        if items.is_empty() {
            return Vec::new();
        }
        let current = thread::current().id();
        let lent = locked(&self.holders).remove(&current);
        if lent {
            self.release();
        }
        let outcome = self.on_workers(items, &work);
        if lent {
            self.wait_for_permit();
            locked(&self.holders).insert(current);
        }
        outcome.unwrap_or_else(|payload| resume_unwind(payload))
    }

    fn on_workers<T: Sync, R: Send>(
        &self,
        items: &[T],
        work: &(impl Fn(&T) -> R + Sync),
    ) -> Result<Vec<R>, Box<dyn Any + Send>> {
        let next = AtomicUsize::new(0);
        let slots: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
        let failure = thread::scope(|scope| {
            let handles: Vec<_> = (0..self.threads.min(items.len()))
                .filter_map(|worker| {
                    thread::Builder::new()
                        .name(format!("ward-analysis-{}", worker + 1))
                        .stack_size(STACK_BYTES)
                        .spawn_scoped(scope, || self.drain(items, work, &next, &slots))
                        .ok()
                })
                .collect();
            handles.into_iter().filter_map(|handle| handle.join().err()).next()
        });
        match failure {
            Some(payload) => Err(payload),
            None => Ok(slots
                .into_inner()
                .unwrap_or_else(PoisonError::into_inner)
                .into_iter()
                .flatten()
                .collect()),
        }
    }

    fn drain<T, R>(
        &self,
        items: &[T],
        work: &impl Fn(&T) -> R,
        next: &AtomicUsize,
        slots: &Mutex<Vec<Option<R>>>,
    ) {
        let _stop = StopOnPanic { next, total: items.len() };
        while next.load(Ordering::SeqCst) < items.len() {
            let _permit = self.acquire();
            let index = next.fetch_add(1, Ordering::SeqCst);
            if let Some(item) = items.get(index) {
                let result = work(item);
                locked(slots)[index] = Some(result);
            }
        }
    }
}
