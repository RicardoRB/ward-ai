pub fn pick() -> u8 {
    if ready() {
        1
    } else if other() {
        2
    } else {
        4
    }
}

pub fn separate() -> u8 {
    if ready() {
        1
    } else {
        2
    }
}

fn ready() -> bool {
    true
}

fn other() -> bool {
    false
}

pub fn text() -> &'static str {
    // if ready() { } else if ready() { }
    "if ready() { } else if ready() { }"
}
