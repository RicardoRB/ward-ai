use std::sync::atomic::{AtomicBool, Ordering};

fn wait(flag: &AtomicBool) {
    while flag.load(Ordering::Acquire) {}
    while !flag.load(Ordering::Relaxed) {}
}
