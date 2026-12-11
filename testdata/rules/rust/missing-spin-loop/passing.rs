use std::sync::atomic::{AtomicBool, Ordering};

fn wait(flag: &AtomicBool) {
    while flag.load(Ordering::Acquire) {
        std::hint::spin_loop();
    }
}

fn busy(flag: &AtomicBool) {
    while flag.load(Ordering::Acquire) {
        work();
    }
}

fn work() {}

fn text() -> &'static str {
    "while flag.load(Ordering::Acquire) {}"
}
// while flag.load(Ordering::Acquire) {}
