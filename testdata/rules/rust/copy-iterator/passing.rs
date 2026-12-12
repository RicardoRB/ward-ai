#[derive(Clone)]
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

#[derive(Clone, Copy)]
pub struct Point {
    x: u32,
}

impl Point {
    pub fn text(&self) -> &'static str {
        // impl Iterator for Point
        "impl Iterator for Point"
    }
}
