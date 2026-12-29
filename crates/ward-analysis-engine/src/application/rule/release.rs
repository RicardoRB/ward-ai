//! Freeing what a run built, off the path to its report.

/// The stack of the thread that frees: that of the run's workers, since it frees what they built.
const STACK_BYTES: usize = 8 * 1024 * 1024;

/// Drops `value` on a thread of its own, which nothing waits for.
///
/// Freeing the graphs, trees, rules, indexes and compiler database of a large project takes a good
/// part of a second, which the report and the end of the process would wait for; a process that
/// ends meanwhile gives the memory back at once. Without the thread, `value` is dropped here.
///
/// Only for values whose drop frees memory and nothing else: not one that writes or deletes a file,
/// ends a process or a thread, releases a lock or waits, since the process may end before it runs
/// to its end, and a panic in it no longer fails the run.
pub fn release<T: Send + 'static>(value: T) {
    let thread = std::thread::Builder::new().name("ward-release".to_owned()).stack_size(STACK_BYTES);
    // A thread that cannot start drops the closure, and `value` with it, at once.
    drop(thread.spawn(move || drop(value)));
}

#[cfg(test)]
mod tests {
    use super::release;
    use std::sync::mpsc::{self, Sender};
    use std::thread::ThreadId;
    use std::time::Duration;

    struct Told(Sender<ThreadId>);

    impl Drop for Told {
        fn drop(&mut self) {
            self.0.send(std::thread::current().id()).expect("told");
        }
    }

    #[test]
    fn a_released_value_is_dropped_on_another_thread() {
        let (told, dropped) = mpsc::channel();
        release(Told(told));
        let on = dropped.recv_timeout(Duration::from_secs(30)).expect("dropped");
        assert_ne!(on, std::thread::current().id());
    }
}
