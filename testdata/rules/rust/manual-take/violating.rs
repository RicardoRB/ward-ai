struct Latch {
    dirty: bool,
}

impl Latch {
    fn drain(&mut self) -> bool {
        if self.dirty {
            self.dirty = false;
            true
        } else {
            false
        }
    }
}

fn flag(mut done: bool) -> bool {
    if done { done = false; true } else { false }
}
