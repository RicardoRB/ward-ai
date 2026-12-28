//! Limits how many files are analysed at once.

use super::work_order::WorkOrder;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::any::Any;
use std::panic::resume_unwind;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

const STACK_BYTES: usize = 8 * 1024 * 1024;

/// How often a helper of [`WorkLimit::with_spare`] looks for a free permit.
const SPARE_POLL: std::time::Duration = std::time::Duration::from_millis(1);

/// A fixed number of permits that threads hold while they analyse a file. A thread that waits for
/// other work lends its permit through [`WorkLimit::map`] or [`WorkLimit::lending`].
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

    fn try_acquire(&self) -> Option<Permit<'_>> {
        let mut free = locked(&self.free);
        *free = free.checked_sub(1)?;
        Some(Permit(self))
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
    /// permit, if it holds one, until the items are done. A panic in `work` ends the call and is
    /// raised again here.
    pub fn map<T: Sync, R: Send>(&self, items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
        if items.is_empty() {
            return Vec::new();
        }
        let outcome = self.lending(|| self.on_workers(items, &work));
        outcome.unwrap_or_else(|payload| resume_unwind(payload))
    }

    /// Applies `work` to every item, on the calling thread with `own` and on one helper thread for
    /// each of `spare`, which works on an item only while it holds a free permit. `after[at]` names
    /// the items, earlier in `items`, that the item at `at` starts after. The calling thread needs
    /// no permit, so the call ends even when every permit is taken: it is for work that others,
    /// holding permits, may be waiting for. A panic in `work` ends the call and is raised again here.
    pub fn with_spare<S: Send, T: Sync>(&self, mut own: S, spare: Vec<S>, items: &[T], after: &[Vec<usize>], work: impl Fn(&mut S, &T) + Sync) {
        let order = WorkOrder::new(after);
        let failure = thread::scope(|scope| {
            let handles: Vec<_> = spare
                .into_iter()
                .take(items.len().saturating_sub(1))
                .filter_map(|state| {
                    let (order, work) = (&order, &work);
                    thread::Builder::new()
                        .name("ward-analysis-helper".to_owned())
                        .stack_size(STACK_BYTES)
                        .spawn_scoped(scope, move || self.help(state, items, order, work))
                        .ok()
                })
                .collect();
            while order.wait() {
                if let Some(taken) = order.take() {
                    work(&mut own, &items[taken.item]);
                }
            }
            handles.into_iter().find_map(|handle| handle.join().err())
        });
        if let Some(payload) = failure {
            resume_unwind(payload);
        }
    }

    fn help<S, T>(&self, mut state: S, items: &[T], order: &WorkOrder, work: &impl Fn(&mut S, &T)) {
        // A helper waits for an item without a permit, and for a permit without an item.
        while order.wait() {
            let Some(_permit) = self.try_acquire() else {
                thread::sleep(SPARE_POLL);
                continue;
            };
            if let Some(taken) = order.take() {
                work(&mut state, &items[taken.item]);
            }
        }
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
            handles.into_iter().find_map(|handle| handle.join().err())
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

    /// No item waits for another.
    fn free(items: usize) -> Vec<Vec<usize>> {
        vec![Vec::new(); items]
    }

    #[test]
    fn a_helper_takes_an_item_only_while_it_holds_a_free_permit() {
        ends(|| {
            let limit = WorkLimit::serial();
            let seen = Mutex::new(Vec::new());
            limit.holding(|| limit.with_spare("own", vec!["helper"], &[1, 2, 3], &free(3), |state, item| locked(&seen).push((*state, *item))));
            assert_eq!(*locked(&seen), [("own", 1), ("own", 2), ("own", 3)], "no permit is free: the caller does it all");
            assert_eq!(*locked(&limit.free), 1);
        });
    }

    #[test]
    fn a_free_permit_lets_a_helper_work_beside_the_caller() {
        ends(|| {
            let limit = WorkLimit::new(2).expect("limit");
            let both = std::sync::Barrier::new(2);
            limit.with_spare((), vec![()], &[1, 2], &free(2), |(), _| {
                both.wait();
            });
            assert_eq!(*locked(&limit.free), 2);
        });
    }

    #[test]
    fn an_item_starts_after_the_earlier_items_it_waits_for_are_done() {
        ends(|| {
            let limit = WorkLimit::new(4).expect("limit");
            let done = Mutex::new(Vec::new());
            // 3 waits for 1 and 2, which wait for 0; the wait of 0 for 3 goes round and does not count.
            let after = [vec![3], vec![0], vec![0], vec![1, 2]];
            limit.with_spare((), vec![(); 3], &[0, 1, 2, 3], &after, |(), item| {
                thread::sleep(Duration::from_millis(10));
                locked(&done).push(*item);
            });
            let done = locked(&done);
            assert_eq!((done[0], done[3]), (0, 3), "{done:?}");
        });
    }

    #[test]
    fn a_panic_ends_the_call_although_later_items_wait_for_the_one_that_panicked() {
        ends(|| {
            for threads in [1, 2] {
                let limit = WorkLimit::new(threads).expect("limit");
                let after = [Vec::new(), vec![0], vec![1]];
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    limit.with_spare((), vec![(); 1], &[0, 1, 2], &after, |(), item| assert_ne!(*item, 0, "the first item stops"));
                }));
                assert!(ran.is_err(), "{threads} threads");
                assert_eq!(*locked(&limit.free), threads, "every permit is back");
            }
        });
    }
}
