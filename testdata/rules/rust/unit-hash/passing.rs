use std::hash::{Hash, Hasher};

fn feed<H: Hasher>(state: &mut H, value: u32) {
    value.hash(state);
    (1, 2).hash(state);
    let text = "().hash(state)";
    // ().hash(state);
    let _ = text;
}
