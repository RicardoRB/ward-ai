pub fn first<T: Clone>(t: T) -> T {
    t
}

pub trait Second {
    fn run<U: Send>(&self, u: U);
}

pub fn third<'a, T: 'a>(t: &'a T) {}

pub fn fourth<T: ?Sized>(t: &T) {}
