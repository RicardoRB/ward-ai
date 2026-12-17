pub fn names(values: &[String]) -> Vec<String> {
    values.iter().cloned().collect()
}

pub fn first_name(values: &[String]) -> Option<String> {
    values.first().cloned()
}

pub fn copied(values: &[u32]) -> Vec<u32> {
    values.iter().copied().collect()
}

#[derive(Clone)]
struct Token(u8);

pub fn tokens(values: &[Token]) -> Vec<Token> {
    values.iter().cloned().collect()
}

struct Shelf;

impl Shelf {
    fn cloned(&self) -> u8 {
        1
    }
}

pub fn own(shelf: &Shelf) -> u8 {
    shelf.cloned()
}

pub fn owned(values: &[u32]) -> Vec<u32> {
    values.iter().map(|value| *value).collect()
}

pub fn slot_name(value: Option<&mut String>) -> Option<String> {
    value.cloned()
}

pub fn slot_copied(value: Option<&mut u32>) -> Option<u32> {
    value.copied()
}
