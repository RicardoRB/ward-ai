//! Work over many small items on the threads of a work limit, with the results of the serial work.

use std::sync::OnceLock;
use ward_analysis_api::domain::port::WorkLimit;

/// How many chunks each thread takes at most, so that a slow chunk leaves work for the others.
const CHUNKS_PER_THREAD: usize = 16;

/// What `work` gives each of `items`, in their order. A limit of one thread works on the calling
/// thread; a panic in `work` is raised here.
pub(super) fn in_chunks<T: Sync, R: Send>(limit: &WorkLimit, items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if limit.threads() == 1 {
        return items.iter().map(work).collect();
    }
    let chunks: Vec<&[T]> = items.chunks((items.len() / (limit.threads() * CHUNKS_PER_THREAD)).max(1)).collect();
    limit.map(&chunks, |chunk| chunk.iter().map(&work).collect::<Vec<_>>()).into_iter().flatten().collect()
}

/// What `one` and `two` give, made at the same time when the limit has two threads; a panic in
/// either is raised here.
pub(super) fn both<A: Send + Sync, B: Send + Sync>(limit: &WorkLimit, one: impl Fn() -> A + Sync, two: impl Fn() -> B + Sync) -> (A, B) {
    let (first, second) = (OnceLock::new(), OnceLock::new());
    if limit.threads() > 1 {
        limit.map(&[true, false], |is_first| {
            if *is_first {
                first.get_or_init(&one);
            } else {
                second.get_or_init(&two);
            }
        });
    }
    (first.into_inner().unwrap_or_else(one), second.into_inner().unwrap_or_else(two))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn the_results_are_in_the_order_of_the_items_however_many_threads_work() {
        let items: Vec<usize> = (0..1000).collect();
        let expected: Vec<usize> = items.iter().map(|item| item * 3).collect();
        for threads in [1, 2, 8] {
            let limit = WorkLimit::new(threads).expect("limit");
            assert_eq!(in_chunks(&limit, &items, |item| item * 3), expected, "{threads} threads");
            assert_eq!(both(&limit, || items.len(), || "two"), (1000, "two"), "{threads} threads");
        }
    }

    #[test]
    fn a_panic_in_the_work_is_raised_on_the_calling_thread() {
        let items: Vec<usize> = (0..1000).collect();
        for threads in [1, 2, 8] {
            let limit = WorkLimit::new(threads).expect("limit");
            let marking = || in_chunks(&limit, &items, |item| assert_ne!(*item, 700, "a mark fails"));
            assert!(catch_unwind(AssertUnwindSafe(marking)).is_err(), "{threads} threads");
            let either = || both(&limit, || 1, || assert_eq!(items.len(), 0, "the second fails"));
            assert!(catch_unwind(AssertUnwindSafe(either)).is_err(), "{threads} threads");
        }
    }
}
