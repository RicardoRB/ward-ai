use std::sync::atomic::AtomicUsize;

static COUNTER: AtomicUsize = AtomicUsize::new(0);
const LIMIT: usize = 4;
const NAME: &str = "counter";

fn text() -> &'static str {
    "const COUNTER: AtomicUsize = AtomicUsize::new(0);"
}
// const COUNTER: AtomicUsize = AtomicUsize::new(0);
