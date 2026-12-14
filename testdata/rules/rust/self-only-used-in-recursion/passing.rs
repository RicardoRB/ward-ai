struct Counter {
    step: u32,
}

impl Counter {
    fn down(&self, n: u32) -> u32 {
        if n > 0 { self.down(n - self.step) } else { 0 }
    }

    fn free(n: u32) -> u32 {
        if n > 0 { Self::free(n - 1) } else { 0 }
    }

    fn other(&self, n: u32) {
        if n > 0 {
            self.helper(n);
        }
    }

    fn helper(&self, n: u32) {}
}

trait Walk {
    fn walk(&self, n: u32) {
        if n > 0 {
            self.walk(n - 1);
        }
    }
}

impl Walk for Counter {
    fn walk(&self, n: u32) {
        if n > 0 {
            self.walk(n - 1);
        }
    }
}

fn plain(n: u32) {
    if n > 0 {
        plain(n - 1);
    }
}
