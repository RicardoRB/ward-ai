pub fn lists(values: &[Vec<u32>]) -> Vec<u32> {
    values.iter().flat_map(|list| list.iter().copied()).collect()
}

pub fn repeated(values: &[u32]) -> Vec<u32> {
    values.iter().flat_map(|value| vec![*value, *value]).collect()
}

pub fn parsed(values: &[&str]) -> Vec<u8> {
    values.iter().flat_map(|value| value.parse::<u8>()).collect()
}

pub fn filtered(values: &[i32]) -> Vec<i32> {
    values.iter().filter_map(|value| value.checked_neg()).collect()
}

struct Bag;

impl Bag {
    fn flat_map(&self, _: fn(u8) -> Option<u8>) -> u8 {
        1
    }
}

pub fn own(bag: &Bag) -> u8 {
    bag.flat_map(|value| Some(value))
}
