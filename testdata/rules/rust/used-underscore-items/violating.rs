fn _helper() -> u32 {
    1
}

const _LIMIT: u32 = 4;

struct Holder;

impl Holder {
    fn _inner() -> u32 {
        2
    }
}

fn run() -> u32 {
    _helper() + _LIMIT + Holder::_inner()
}

mod config {
    pub const _DEPTH: u32 = 1;
}

use crate::support;

fn more() -> u32 {
    config::_DEPTH + support::_value() + crate::_helper_two() + _named_mode()
}
