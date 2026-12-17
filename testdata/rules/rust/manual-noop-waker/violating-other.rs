use std::sync::Arc;
use std::task::{Context, Wake, Waker};

struct Idle;

impl Wake for Idle {
    fn wake(self: Arc<Self>) {}
}
