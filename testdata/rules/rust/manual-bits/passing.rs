use std::mem::size_of;

fn width() -> u32 {
    u32::BITS
}

fn bytes() -> usize {
    size_of::<u32>()
}

fn other() -> usize {
    size_of::<u32>() * 4 + size_of::<String>() * 8
}

fn text() -> &'static str {
    "size_of::<u32>() * 8"
}
// size_of::<u32>() * 8
