pub struct Counter {
    pub total: u32,
}

impl Counter {
    pub fn limit(&self) -> u32 {
        100
    }

    pub fn double(&mut self, value: u32) -> u32 {
        value * 2
    }
}

impl Counter {
    pub(crate) fn capacity(&self) -> usize {
        CAPACITY
    }

    pub(super) fn is_closed(&self, state: &State) -> bool {
        state.closed
    }

    fn duration(&self, ticks: u64) -> Duration {
        Duration::from_millis(ticks)
    }
}

struct Left;
struct Right;

impl Left {
    fn describe(&self) {
        print();
    }
}

impl Right {
    fn describe(&self) {
        print();
    }
}
