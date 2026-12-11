pub fn identity<T>(value: T) -> T {
    value
}

pub fn bounded<I, T>(items: I) -> usize
where
    I: Iterator<Item = T>,
{
    items.count()
}

pub trait Maker {
    fn make<T>() -> u8;
}

impl Maker for Thing {
    fn make<T>() -> u8 {
        1
    }
}

// fn make<T>() {}
pub const TEXT: &str = "fn make<T>() {}";
