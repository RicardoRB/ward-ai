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
