//! What one command run may do that the check options decide before the gates are built.

use std::cell::Cell;

/// Whether the run may use the network for advisory data. One instance lives for the run;
/// `ward check --offline` switches it before the gates are built.
#[derive(Debug, Default)]
pub struct RunMode {
    offline: Cell<bool>,
}

impl RunMode {
    pub fn use_offline(&self, value: bool) {
        self.offline.set(value);
    }

    pub fn offline(&self) -> bool {
        self.offline.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_online_until_it_is_switched() {
        let mode = RunMode::default();
        assert!(!mode.offline());
        mode.use_offline(true);
        assert!(mode.offline());
    }
}
