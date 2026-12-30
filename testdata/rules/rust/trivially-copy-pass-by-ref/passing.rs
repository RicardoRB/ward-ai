fn double(value: u32) -> u32 {
    value * 2
}

fn grow(value: &mut u32, name: &str, wide: &u128, items: &Vec<u8>) {
    *value += name.len() as u32 + *wide as u32 + items.len() as u32;
}

pub fn exported(value: &u32) -> u32 {
    *value
}

struct Meter;

impl Meter {
    pub fn scale(&self, factor: &i64) -> i64 {
        *factor
    }
}

impl PartialEq<u32> for Meter {
    fn eq(&self, other: &u32) -> bool {
        *other == 0
    }
}

fn text() -> &'static str {
    // fn double(value: &u32)
    "fn double(value: &u32)"
}

fn same(value: &u32) -> &u32 {
    value
}

fn address(value: &u32) -> *const u32 {
    value as *const u32
}

fn wrapped<'a>(value: &'a u8) -> Option<&'a u8> {
    if ready() {
        return Some(value);
    }
    None
}
