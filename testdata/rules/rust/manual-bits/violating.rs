use std::mem::size_of;

fn width() -> usize {
    size_of::<u32>() * 8
}

fn reversed() -> usize {
    8 * std::mem::size_of::<u64>()
}
