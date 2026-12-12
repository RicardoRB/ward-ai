struct Latch {
    dirty: bool,
    other: bool,
}

impl Latch {
    fn drain(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    fn mixed(&mut self) -> bool {
        if self.dirty {
            self.other = false;
            true
        } else {
            false
        }
    }

    fn keeps(&mut self) -> bool {
        if self.dirty {
            self.dirty = false;
            true
        } else {
            true
        }
    }
}

fn show() -> &'static str {
    // if done { done = false; true } else { false }
    "if done { done = false; true } else { false }"
}
