pub fn first<T>(t: T) -> T
where
    T: Clone,
{
    t
}

pub struct Second<T: Copy>(T);

impl<T: Copy> Second<T> {
    pub fn run(&self) {}
}

pub fn third(t: impl Clone) {}

pub fn fourth<T>(t: T) {}

pub fn fifth() {
    struct Inner<T: Copy>(T);
}
