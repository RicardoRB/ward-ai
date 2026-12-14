trait Wake {
    fn wake(self);
}

struct Idle;

impl Wake for Idle {
    fn wake(self) {}
}
