#[derive(Clone, Copy)]
pub struct Counter {
    next: u32,
}

impl Iterator for Counter {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        self.next += 1;
        Some(self.next)
    }
}
