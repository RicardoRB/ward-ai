pub fn pick() -> u8 {
    if ready() {
        1
    } else if other() {
        2
    } else if ready() {
        3
    } else {
        4
    }
}

fn ready() -> bool {
    true
}

fn other() -> bool {
    false
}
