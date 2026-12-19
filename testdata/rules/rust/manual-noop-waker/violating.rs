use std::sync::Arc;
use std::task::Wake;

struct MyWaker;

impl Wake for MyWaker {
    fn wake(self: Arc<Self>) {}
    fn wake_by_ref(self: &Arc<Self>) {}
}

struct Qualified;

impl std::task::Wake for Qualified {
    fn wake(self: Arc<Self>) {
        // nothing to wake
    }
}

struct Made;

impl std::task::Wake for Made {
    fn wake(self: Arc<Self>) {}
}

fn made() -> std::task::Waker {
    std::task::Waker::from(Arc::new(Made))
}

struct Chained;

impl std::task::Wake for Chained {
    fn wake(self: Arc<Self>) {}
}

fn chained() -> std::task::Waker {
    Arc::new(Chained).into()
}
