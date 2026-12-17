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
