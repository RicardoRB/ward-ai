//! Limits how many files are analysed at once.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::any::Any;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

const STACK_BYTES: usize = 8 * 1024 * 1024;

/// A fixed number of permits that threads hold while they analyse a file. A thread that waits for
/// other work lends its permit through [`WorkLimit::map`] or [`WorkLimit::lending`].
pub struct WorkLimit {
    threads: usize,
    free: Mutex<usize>,
    released: Condvar,
    holders: Mutex<HashSet<ThreadId>>,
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

    /// Runs `task`, which waits for work of other threads, without the permit of the calling
    /// thread, if it holds one, and takes the permit back afterwards. A panic in `task` ends the
    /// thread's claim on the permit.
    pub fn lending<R>(&self, task: impl FnOnce() -> R) -> R {
        let current = thread::current().id();
        let lent = locked(&self.holders).remove(&current);
        if lent {
            self.release();
        }
        let result = task();
        if lent {
            self.wait_for_permit();
            locked(&self.holders).insert(current);
        }
        result
    }

    /// Applies `work` to every item on up to `threads` worker threads, each holding a permit while
    /// it works, and returns the results in the order of the items. The calling thread lends its
    /// permit, if it holds one, until the items are done. When the system starts no thread, or
    /// fewer than asked for, the items that no worker takes are done on the calling thread. A panic
    /// in `work` ends the call and is raised again here.
    pub fn map<T: Sync, R: Send>(&self, items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
        self.map_starting(items, work, |_| Ok(()))
    }

    /// [`Self::map`], starting each worker only when `start` lets it, so that tests can fail a start.
    fn map_starting<T: Sync, R: Send>(&self, items: &[T], work: impl Fn(&T) -> R + Sync, start: impl Fn(usize) -> io::Result<()>) -> Vec<R> {
        if items.is_empty() {
            return Vec::new();
        }
        let outcome = self.lending(|| self.on_workers(items, &work, &start));
        outcome.unwrap_or_else(|payload| resume_unwind(payload))
    }

    fn on_workers<T: Sync, R: Send>(
        &self,
        items: &[T],
        work: &(impl Fn(&T) -> R + Sync),
        start: &impl Fn(usize) -> io::Result<()>,
    ) -> Result<Vec<R>, Box<dyn Any + Send>> {
        let next = AtomicUsize::new(0);
        let slots: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
        let failure = thread::scope(|scope| {
            let handles: Vec<_> = (0..self.threads.min(items.len()))
                .filter_map(|worker| {
                    let spawned = start(worker).and_then(|()| {
                        thread::Builder::new()
                            .name(format!("ward-analysis-{}", worker + 1))
                            .stack_size(STACK_BYTES)
                            .spawn_scoped(scope, || self.drain(items, work, &next, &slots))
                    });
                    spawned.inspect_err(|error| log::debug!("event=analysis-thread-failed worker={} error={}", worker + 1, error.kind())).ok()
                })
                .collect();
            handles.into_iter().find_map(|handle| handle.join().err())
        });
        if let Some(payload) = failure {
            return Err(payload);
        }
        // What no worker took: everything when none started, else normally nothing.
        catch_unwind(AssertUnwindSafe(|| self.drain(items, work, &next, &slots)))?;
        let slots = slots.into_inner().unwrap_or_else(PoisonError::into_inner);
        let results: Vec<R> = slots.into_iter().flatten().collect();
        assert_eq!(results.len(), items.len(), "an item of a map has no result");
        Ok(results)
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
            // Held as [`Self::holding`] holds it, so that `work` can lend it while it waits.
            self.holding(|| {
                let index = next.fetch_add(1, Ordering::SeqCst);
                if let Some(item) = items.get(index) {
                    let result = work(item);
                    locked(slots)[index] = Some(result);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    /// Runs `task` on a thread of its own and fails when it has not ended after half a minute.
    fn ends(task: impl FnOnce() + Send + 'static) {
        let (done, ended) = mpsc::channel();
        thread::spawn(move || {
            task();
            done.send(()).expect("send");
        });
        ended.recv_timeout(Duration::from_secs(30)).expect("the work ends");
    }

    #[test]
    fn workers_that_wait_without_their_permit_leave_it_for_the_work_they_wait_for() {
        ends(|| {
            for threads in [1, 2] {
                let limit = WorkLimit::new(threads).expect("limit");
                let gate = Mutex::new(());
                let held = locked(&gate);
                thread::scope(|scope| {
                    let waiting = scope.spawn(|| limit.map(&[1, 2, 3], |_| limit.lending(|| drop(locked(&gate)))));
                    assert_eq!(limit.map(&[1, 2], |item| *item), [1, 2], "the permits are free while the workers wait");
                    drop(held);
                    assert_eq!(waiting.join().expect("waiting").len(), 3);
                });
                assert_eq!(*locked(&limit.free), threads, "every permit is back");
            }
        });
    }

    /// Lets the first `workers` workers start and fails the start of the others.
    fn first(workers: usize) -> impl Fn(usize) -> io::Result<()> {
        move |worker| if worker < workers { Ok(()) } else { Err(io::Error::from(io::ErrorKind::WouldBlock)) }
    }

    fn permits_are_back(limit: &WorkLimit) {
        assert_eq!(*locked(&limit.free), limit.threads(), "every permit is back");
        assert!(locked(&limit.holders).is_empty(), "no thread holds a permit");
    }

    #[test]
    fn a_map_whose_workers_do_not_start_gives_every_result_in_order() {
        ends(|| {
            let items: Vec<usize> = (0..50).collect();
            for started in [0, 1, 3] {
                let limit = WorkLimit::new(4).expect("limit");
                assert_eq!(limit.map_starting(&items, |item| *item, first(started)), items, "{started} started");
                permits_are_back(&limit);
                limit.holding(|| {
                    assert_eq!(limit.map_starting(&items, |item| *item, first(started)), items, "{started} started, the caller holds");
                    assert!(locked(&limit.holders).contains(&thread::current().id()), "the caller has its permit back");
                    assert_eq!(*locked(&limit.free), 3);
                });
                permits_are_back(&limit);
            }
        });
    }

    #[test]
    fn a_panic_in_the_work_surfaces_with_its_message_however_many_workers_start() {
        ends(|| {
            for started in [0, 1, 2] {
                let limit = WorkLimit::new(2).expect("limit");
                let run = || limit.map_starting(&[1, 2, 3], |item| assert_ne!(*item, 2, "item two fails"), first(started));
                let payload = catch_unwind(AssertUnwindSafe(run)).expect_err("the panic surfaces");
                assert!(payload.downcast_ref::<String>().is_some_and(|message| message.contains("item two fails")), "{started} started");
                permits_are_back(&limit);
                limit.holding(|| assert!(catch_unwind(AssertUnwindSafe(run)).is_err()));
                permits_are_back(&limit);
            }
        });
    }

    #[test]
    fn a_map_in_a_map_with_one_permit_and_no_workers_ends() {
        ends(|| {
            let limit = WorkLimit::new(1).expect("limit");
            let inner = |outer: &usize| limit.map_starting(&[*outer, 10], |item| *item, first(0));
            let found = limit.holding(|| limit.map_starting(&[1, 2], inner, first(0)));
            assert_eq!(found, [vec![1, 10], vec![2, 10]]);
            permits_are_back(&limit);
        });
    }
}
