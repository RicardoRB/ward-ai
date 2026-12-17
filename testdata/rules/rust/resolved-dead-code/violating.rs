fn forgotten_helper() -> u8 {
    1
}

const UNUSED_LIMIT: u32 = 3;

struct Orphan;

pub(crate) fn crate_private() {}

pub fn api() -> u8 {
    2
}
