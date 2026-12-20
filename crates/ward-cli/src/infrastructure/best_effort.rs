//! Steps whose failure is harmless: the failure is logged, never raised.

use std::fmt::Display;

/// Drops the error of a step that is only a courtesy (a temporary file to remove, a process to
/// stop), after naming it as the `key=value` event `event` on the debug log.
pub fn best_effort<T, E: Display>(event: &str, result: Result<T, E>) {
    if let Err(error) = result {
        log::debug!("event={event} error={error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_step_is_dropped_and_a_successful_one_too() {
        best_effort("cleanup-failed", Err::<(), _>("gone"));
        best_effort("cleanup-failed", Ok::<(), &str>(()));
    }
}
