struct Counter;

impl Counter {
    fn down(&self, n: u32) {
        if n > 0 {
            self.down(n - 1);
        }
    }

    fn up(&mut self, n: u32) {
        if n > 0 {
            Self::up(self, n - 1);
        }
    }
}
