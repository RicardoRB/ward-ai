pub fn first<T>(value: T) -> T {
    value
}

pub struct Holder<Item>(Item);

// fn first<u32>(value: u32) {}
pub const TEXT: &str = "fn first<u32>(value: u32) {}";
