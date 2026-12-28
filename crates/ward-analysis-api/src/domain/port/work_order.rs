//! The order of items of which some wait for others, shared by the threads that work them off.
use std::collections::BTreeSet;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

/// Which items are ready, and what the others still wait for. An item is named by its position.
pub(super) struct WorkOrder {
    state: Mutex<State>,
    changed: Condvar,
    /// The items that wait for each item.
    waiting: Vec<Vec<usize>>,
}

struct State {
    ready: BTreeSet<usize>,
    missing: Vec<usize>,
    /// The items not done yet; 0 also once a thread's work has panicked.
    left: usize,
}

/// An item taken from the order: it is done when this is dropped, and when that is by a panic no
/// thread takes a further item.
pub(super) struct Taken<'a> {
    order: &'a WorkOrder,
    pub(super) item: usize,
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.order.stop();
        } else {
            self.order.done(self.item);
        }
    }
}

impl WorkOrder {
    /// The order of as many items as `after` is long, where `after[item]` names the items that
    /// `item` waits for. Only a wait for an earlier item counts, so no wait goes round in a circle.
    pub(super) fn new(after: &[Vec<usize>]) -> Self {
        let mut waiting = vec![Vec::new(); after.len()];
        let mut missing = vec![0; after.len()];
        for (item, waits) in after.iter().enumerate() {
            for &earlier in waits.iter().filter(|&&earlier| earlier < item) {
                waiting[earlier].push(item);
                missing[item] += 1;
            }
        }
        let ready = (0..after.len()).filter(|&item| missing[item] == 0).collect();
        Self { state: Mutex::new(State { ready, missing, left: after.len() }), changed: Condvar::new(), waiting }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until an item is ready, false when none ever will be.
    pub(super) fn wait(&self) -> bool {
        let mut state = self.state();
        while state.ready.is_empty() && state.left > 0 {
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
        state.left > 0
    }

    /// The first ready item, unless another thread took it.
    pub(super) fn take(&self) -> Option<Taken<'_>> {
        let mut state = self.state();
        if state.left == 0 {
            return None;
        }
        state.ready.pop_first().map(|item| Taken { order: self, item })
    }

    fn done(&self, item: usize) {
        let mut state = self.state();
        state.left = state.left.saturating_sub(1);
        for &later in &self.waiting[item] {
            state.missing[later] -= 1;
            if state.missing[later] == 0 {
                state.ready.insert(later);
            }
        }
        self.changed.notify_all();
    }

    fn stop(&self) {
        self.state().left = 0;
        self.changed.notify_all();
    }
}
