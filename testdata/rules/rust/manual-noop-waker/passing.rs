use std::sync::Arc;
use std::task::Wake;
use std::sync::atomic::{AtomicBool, Ordering};

struct Flag(AtomicBool);

impl Wake for Flag {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

struct Half;

impl Wake for Half {
    fn wake(self: Arc<Self>) {}
    fn wake_by_ref(self: &Arc<Self>) {
        println!("woken");
    }
}

struct Owner {
    peer: Vec<u8>,
}

impl Wake for Owner {
    fn wake(self: Arc<Self>) {}
}

struct Watched;

impl Wake for Watched {
    fn wake(self: Arc<Self>) {}
}

impl Drop for Watched {
    fn drop(&mut self) {
        println!("dropped");
    }
}

struct Tuple(u8);

impl Wake for Tuple {
    fn wake(self: Arc<Self>) {}
}
