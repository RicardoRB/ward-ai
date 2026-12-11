fn power() -> u32 {
    2u32.pow(8)
}

fn shifted() -> u32 {
    1 << 8
}

fn mask(x: u32) -> u32 {
    x ^ 8
}

fn other() -> u32 {
    3 ^ 5
}

fn text() -> &'static str {
    "2 ^ 8"
}
// 2 ^ 8
