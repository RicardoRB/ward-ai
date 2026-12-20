use std::time::{Duration, Instant};

fn past() -> Instant {
    let earlier = Instant::now() - Duration::from_secs(1);
    earlier
}

fn window(length: Duration) -> Instant {
    Instant::now() - length
}

fn unresolved(start: other_clock::Instant) {
    let _ = Instant::now() - start;
}

mod own {
    pub struct Instant;

    impl Instant {
        pub fn now() -> Instant {
            Instant
        }
    }

    impl std::ops::Sub<Instant> for Instant {
        type Output = u8;

        fn sub(self, _other: Instant) -> u8 {
            0
        }
    }

    pub fn gap(start: Instant) -> u8 {
        Instant::now() - start
    }
}
